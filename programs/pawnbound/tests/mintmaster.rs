mod common;

use {
    common::*,
    pawnbound::{
        monsters::{Kind, Monster, MINTMASTER},
        CALM_TICKS, MINTMASTER_BLANKS, MINTMASTER_DUST_PERCENT, MINTMASTER_HIT,
        MINTMASTER_REST_TICKS, MINTMASTER_WARNING_TICKS, MINTMASTER_WINDUP_TICKS,
        MINTMASTER_WITHIN_PERCENT, RESPAWN_TICKS, ROAM_TICKS, SLIME_DROP_PERCENT, SLIME_HEALTH,
        TICK_SLOTS,
    },
    Direction::{Left, Right},
};

/// The floor in front of the coin press of the squad map. The row is open
/// floor to either side of it.
const PRESS: (u8, u8) = (23, 24);
const HEALTH: u8 = 30;
const SLIME_DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;
/// What one point of his health knocks off him.
const DROP: u64 = SLIME_DROP * MINTMASTER_DUST_PERCENT / 100;

fn mintmaster(w: &World, run: Pubkey) -> Monster {
    w.monsters(run).list[MINTMASTER]
}

fn put_him(w: &mut World, run: Pubkey, (x, y): (u8, u8), health: u8) {
    w.set_monsters(run, |monsters| {
        monsters.list[MINTMASTER] = Monster {
            kind: Kind::Mintmaster,
            x,
            y,
            health,
            home: Some([PRESS.0, PRESS.1]),
            ..Default::default()
        };
    });
}

/// The Mintmaster awake in front of his press, the calm over, and one hero
/// `gap` steps to his right. No slime is near enough to notice them.
fn before_him(gap: u8) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    w.ticks(run, CALM_TICKS);
    w.place(run, &host, (PRESS.0 + gap, PRESS.1));
    put_him(&mut w, run, PRESS, HEALTH);
    (w, host, run)
}

#[test]
fn the_dice_set_when_he_wakes_as_the_gate_opens() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Squad, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| monsters.health[0] = u16::MAX);
    let gate = w.run(run).gate_tick();

    // Until then nobody can tell when: there is nothing to read.
    w.ticks(run, gate);
    assert_eq!(w.monsters(run).mintmaster_at, 0);
    assert_eq!(mintmaster(&w, run).health, 0);
    // And from then on the Usurer lends nothing.
    w.place(run, &host, Map::of(RoomSize::Squad).stalls()[0]);
    w.ticks(run, 1);
    fails_with(w.borrow(run, &host, PURSE), "StallClosed");

    let open_for = (RoomSize::Squad.run_slots() / TICK_SLOTS) as u32 - gate;
    let at = w.monsters(run).mintmaster_at;
    // The press is heard for five seconds first.
    let soonest = gate + MINTMASTER_WARNING_TICKS;
    let window = soonest..soonest + open_for * MINTMASTER_WITHIN_PERCENT / 100;
    assert!(window.contains(&at), "{at} is not in {window:?}");
    assert_eq!(mintmaster(&w, run).health, 0);
}

#[test]
fn he_wakes_in_front_of_his_press_once() {
    let (mut w, _, run) = alone();
    w.set_monsters(run, |monsters| monsters.mintmaster_at = monsters.ticks + 2);
    w.ticks(run, 2);
    assert_eq!(mintmaster(&w, run).health, 0);

    w.ticks(run, 1);
    let him = mintmaster(&w, run);
    assert_eq!((him.kind, him.health), (Kind::Mintmaster, HEALTH));
    assert_eq!((him.x, him.y), PRESS);
    assert_eq!(Map::of(RoomSize::Squad).press(), PRESS);
    assert_eq!(w.monsters(run).mintmaster_at, 0);

    // Once he has fallen he stays down.
    w.set_monsters(run, |monsters| monsters.list[MINTMASTER].health = 0);
    w.ticks(run, 2 * RESPAWN_TICKS as u32);
    assert_eq!(mintmaster(&w, run).health, 0);
}

#[test]
fn a_solo_hero_meets_a_weaker_one() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Solo, &[host]);
    w.set_monsters(run, |monsters| monsters.mintmaster_at = 1);
    w.ticks(run, 2);
    assert_eq!(mintmaster(&w, run).health, 12);
    assert!(RoomSize::Solo.mintmaster_health() < RoomSize::Duel.mintmaster_health());
}

#[test]
fn nothing_stands_on_his_tile_while_he_sleeps() {
    let (mut w, host, run) = alone();
    w.place(run, &host, (PRESS.0 + 1, PRESS.1));
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Left, number), "Blocked");

    // Once he is up and gone from it, it is floor like any other.
    put_him(&mut w, run, (PRESS.0 - 3, PRESS.1), HEALTH);
    step(&mut w, run, &host, Left);
    assert_eq!(position(&w, run, &host), PRESS);
}

#[test]
fn his_hammer_throws_whoever_is_within_two_steps() {
    let (mut w, _, run) = before_him(2);
    w.ticks(run, 1);
    assert!(mintmaster(&w, run).aim.is_some());
    w.ticks(run, MINTMASTER_WINDUP_TICKS as u32 - 1);
    assert_eq!(w.monsters(run).damage[0], 0);

    w.ticks(run, 1);
    assert_eq!(w.monsters(run).damage[0], MINTMASTER_HIT);
    let him = mintmaster(&w, run);
    assert_eq!((him.aim, him.wait), (None, MINTMASTER_REST_TICKS));
}

#[test]
fn a_step_out_of_its_reach_saves_them() {
    let (mut w, host, run) = before_him(2);
    w.ticks(run, 1);
    step(&mut w, run, &host, Right);
    w.ticks(run, MINTMASTER_WINDUP_TICKS as u32);
    assert_eq!(mintmaster(&w, run).wait, MINTMASTER_REST_TICKS);
    assert_eq!(w.monsters(run).damage[0], 0);
}

#[test]
fn he_does_not_lift_it_for_someone_three_steps_away() {
    let (mut w, _, run) = before_him(3);
    w.ticks(run, 1);
    assert_eq!(mintmaster(&w, run).aim, None);
}

#[test]
fn after_a_blow_he_stands_until_he_has_lifted_it_again() {
    let (mut w, host, run) = before_him(2);
    w.set_monsters(run, |monsters| monsters.health[0] = u16::MAX);
    w.ticks(run, 1 + MINTMASTER_WINDUP_TICKS as u32);
    w.place(run, &host, (PRESS.0 + 5, PRESS.1));

    w.ticks(run, MINTMASTER_REST_TICKS as u32 - 1);
    assert_eq!((mintmaster(&w, run).x, mintmaster(&w, run).y), PRESS);
    // Then he comes after them, two tiles a second.
    w.ticks(run, 4);
    assert_eq!(mintmaster(&w, run).x, PRESS.0 + 2);
}

#[test]
fn he_goes_back_to_his_press_when_nobody_is_near() {
    let (mut w, _, run) = alone();
    w.ticks(run, CALM_TICKS);
    put_him(&mut w, run, (PRESS.0 - 8, PRESS.1), HEALTH);
    w.ticks(run, 2 * ROAM_TICKS);
    assert_eq!(mintmaster(&w, run).x, PRESS.0 - 6);
}

#[test]
fn every_hit_knocks_dust_off_him() {
    let (mut w, host, run) = before_him(1);
    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(w.player(run, &host).dust, DROP);
    assert_eq!(mintmaster(&w, run).health, HEALTH - 1);

    // More for a hero who has borrowed, as with any kill.
    w.set_player(run, &host, |player| player.borrowed = PURSE);
    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(w.player(run, &host).dust, 3 * DROP);
}

#[test]
fn a_blow_of_double_strength_knocks_off_twice_as_much() {
    let (mut w, host, run) = before_him(1);
    w.set_player(run, &host, |player| player.strong_until_slot = u64::MAX);
    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(w.player(run, &host).dust, 2 * DROP);
    assert_eq!(mintmaster(&w, run).health, HEALTH - 2);
}

#[test]
fn no_blow_moves_him_or_stops_his_hammer() {
    let (mut w, host, run) = before_him(1);
    w.ticks(run, 1);
    let winding = mintmaster(&w, run);
    assert!(winding.aim.is_some());

    swing(&mut w, run, &host, Left).unwrap();
    let him = mintmaster(&w, run);
    assert_eq!((him.x, him.y), PRESS);
    assert_eq!(him.aim, winding.aim);
    w.ticks(run, MINTMASTER_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[0], MINTMASTER_HIT);
}

#[test]
fn at_every_third_he_spills_a_fragment_and_strikes_blanks() {
    let (mut w, host, run) = before_him(1);
    let third = HEALTH / 3;
    put_him(&mut w, run, PRESS, HEALTH - third + 1);
    // Three slimes of the pack are dead, far away.
    w.set_monsters(run, |monsters| {
        for slime in &mut monsters.list[..3] {
            (slime.health, slime.wait) = (0, RESPAWN_TICKS);
        }
    });

    swing(&mut w, run, &host, Left).unwrap();
    let fragments: u8 = w.player(run, &host).fragments.iter().sum();
    assert_eq!(fragments, 1);
    // Two of them wake two steps from him: to his right, behind the hero,
    // and below. Above him is the press.
    let list = w.monsters(run).list;
    let woken: Vec<_> = list[..3].iter().filter(|slime| slime.health > 0).collect();
    assert_eq!(woken.len(), MINTMASTER_BLANKS);
    assert_eq!((woken[0].x, woken[0].y), (PRESS.0 + 2, PRESS.1));
    assert_eq!((woken[1].x, woken[1].y), (PRESS.0, PRESS.1 + 2));
    assert!(woken.iter().all(|slime| slime.health == SLIME_HEALTH));

    // Not again until the next third.
    swing(&mut w, run, &host, Left).unwrap();
    let fragments: u8 = w.player(run, &host).fragments.iter().sum();
    assert_eq!(fragments, 1);
    assert_eq!(
        w.monsters(run).list[..3]
            .iter()
            .filter(|s| s.health > 0)
            .count(),
        2
    );
}

#[test]
fn the_blow_that_fells_him_pays_like_a_slime_on_top() {
    let (mut w, host, run) = before_him(1);
    put_him(&mut w, run, PRESS, 1);
    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(mintmaster(&w, run).health, 0);
    assert_eq!(w.player(run, &host).dust, DROP + SLIME_DROP);

    fails_with(swing(&mut w, run, &host, Left), "Missed");
    w.ticks(run, 2 * RESPAWN_TICKS as u32);
    assert_eq!(mintmaster(&w, run).health, 0);
}

#[test]
fn his_hoard_is_what_the_run_set_aside_for_him() {
    // Felled by heroes who all borrowed the most, point by point.
    let (w, _, run) = alone();
    let state = w.run(run);
    let hoard = HEALTH as u64 * state.mintmaster_drop(state.loan_limit());
    assert_eq!(RoomSize::Squad.mintmaster_health(), HEALTH);
    assert_eq!(hoard, HEALTH as u64 * 3 * DROP);
}
