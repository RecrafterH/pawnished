mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, HOARDER, IMPS, MASTER},
        DEBT_STIR_PERCENT, HEART_HEAL, HEART_SLOTS, HOARDER_DISTANCE, HOARDER_HEALTH,
        HOARDER_TICKS, IMP_AFTER_GATE_TICKS, LOAN_PURSES, MAX_TICKS_PER_CALL, RESPAWN_TICKS,
        SLIME_DROP_PERCENT, SLIME_HEALTH, SURGE_PERCENT, TICK_SLOTS, WAKE_DISTANCE,
    },
};

fn steps((ax, ay): (u8, u8), (bx, by): (u8, u8)) -> u8 {
    ax.abs_diff(bx) + ay.abs_diff(by)
}

/// Strikes a slime dead without a fight.
fn fell(w: &mut World, run: Pubkey, slime: usize) {
    w.set_monsters(run, |monsters| {
        monsters.list[slime].health = 0;
        monsters.list[slime].wait = RESPAWN_TICKS;
    });
}

/// The ticks a slime that died just now stays dead.
fn ticks_dead(w: &mut World, run: Pubkey, slime: usize) -> u32 {
    w.catch_up(run);
    fell(w, run, slime);
    let died = w.monsters(run).ticks;
    while w.monsters(run).list[slime].health == 0 {
        w.ticks(run, 1);
    }
    w.monsters(run).ticks - died
}

/// Puts a monster in front of the hero of `slime_at_their_feet`, in place
/// of the slime that waits there.
fn at_their_feet(w: &mut World, run: Pubkey, slot: usize, kind: Kind, health: u8) {
    w.set_monsters(run, |monsters| {
        monsters.list[NEAR].health = 0;
        monsters.list[slot] = Monster {
            kind,
            x: 8,
            y: 4,
            health,
            ..Default::default()
        };
    });
}

fn slimes_awake(w: &World, run: Pubkey) -> usize {
    let monsters = w.monsters(run);
    let awake = monsters.list.iter().filter(|m| m.health > 0);
    awake.filter(|m| m.kind != Kind::Hoarder).count()
}

#[test]
fn a_dead_slime_wakes_again_after_twelve_seconds() {
    let (mut w, _, run) = alone();
    assert_eq!(ticks_dead(&mut w, run, NEAR), RESPAWN_TICKS as u32);
    let back = w.monsters(run).list[NEAR];
    assert_eq!((back.kind, back.health), (Kind::Slime, SLIME_HEALTH));
}

#[test]
fn nothing_wakes_where_a_hero_would_see_it_or_by_the_gate() {
    let (mut w, host, run) = alone();
    let map = first_map(RoomSize::Squad);
    // Wherever the hero waits, the dead come back somewhere else.
    for &lair in map.lairs().iter().step_by(4) {
        w.place(run, &host, lair);
        fell(&mut w, run, NEAR);
        // Kept whole all the while: only a hero who is still there has to
        // be kept from seeing it.
        while w.monsters(run).list[NEAR].health == 0 {
            w.set_monsters(run, |monsters| monsters.damage[0] = 0);
            w.ticks(run, 1);
        }
        // Where it rose: it may have taken a step of its own since.
        let [x, y] = w.monsters(run).list[NEAR].home.unwrap();
        let at = (x, y);
        assert!(map.lairs().contains(&at));
        assert!(steps(at, position(&w, run, &host)) >= WAKE_DISTANCE);
        assert!(map.from_gate(at.0, at.1) >= WAKE_DISTANCE);
    }
}

#[test]
fn every_kill_leaves_a_little_less_dust() {
    let (mut w, host, run) = slime_at_their_feet();
    let budget = w.run(run).loot_budget();
    assert_eq!(w.monsters(run).loot_left, budget);

    hunt(&mut w, run, &host, NEAR);
    let first = w.player(run, &host).pouch();
    assert_eq!(first, PURSE * SLIME_DROP_PERCENT / 100);

    w.place(run, &host, (8, 3));
    at_their_feet(&mut w, run, NEAR, Kind::Slime, 1);
    hunt(&mut w, run, &host, NEAR);
    let second = w.player(run, &host).pouch() - first;
    assert_eq!(second, first * (budget - first) / budget);
    assert!(second < first);
    assert_eq!(w.monsters(run).loot_left, budget - first - second);
}

#[test]
fn the_monsters_of_a_run_never_leave_more_than_its_budget() {
    let (w, host, run) = alone();
    let mut state = w.run(run);
    let mut monsters = w.monsters(run);
    let budget = state.loot_budget();

    // Every kill by a hero with the largest loan and a Ring of Greed, of
    // the good the run is after, far more often than a run has time for.
    state.run_id = Good::Dust as u64;
    let mut greedy = w.player(run, &host);
    greedy.borrowed = LOAN_PURSES * PURSE;
    greedy.worn[0] = Gear::Ring;
    let (mut left, mut last) = (0, u64::MAX);
    for _ in 0..5_000 {
        let had = greedy.pouch();
        monsters.leave_loot(&state, &mut greedy, NEAR);
        let dust = greedy.pouch() - had;
        assert!(dust <= last);
        (left, last) = (left + dust, dust);
    }
    assert!(left <= budget);
    assert_eq!(left + monsters.loot_left, budget);
    // What the vault set aside covers all of it at the highest price.
    assert!(state.drop_budget() >= budget);
}

#[test]
fn the_dead_come_back_faster_the_more_the_room_owes() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, first_map(RoomSize::Squad).stalls()[0]);
    w.borrow(run, &host, LOAN_PURSES * PURSE).unwrap();

    // Borrowed to the limit, the room gets its dead back half as fast
    // again, and no faster than that.
    let ticks = ticks_dead(&mut w, run, NEAR) as u64;
    let quickest = RESPAWN_TICKS as u64 * 100 / (100 + DEBT_STIR_PERCENT);
    assert!((quickest..=quickest + 1).contains(&ticks), "{ticks} ticks");
}

#[test]
fn half_a_loan_stirs_the_dungeon_half_as_much() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, first_map(RoomSize::Squad).stalls()[0]);
    w.borrow(run, &host, LOAN_PURSES * PURSE / 2).unwrap();
    let ticks = ticks_dead(&mut w, run, NEAR) as u64;
    let expected = RESPAWN_TICKS as u64 * 100 / (100 + DEBT_STIR_PERCENT / 2);
    assert!((expected..=expected + 1).contains(&ticks), "{ticks} ticks");
}

#[test]
fn more_slimes_wake_when_the_gate_opens_and_the_dead_return_twice_as_fast() {
    let (mut w, _, run) = alone();
    let pack = first_map(RoomSize::Squad).slimes();
    let gate = w.run(run).gate_tick();
    w.ticks(run, gate);
    assert_eq!(w.monsters(run).ticks, gate);
    assert_eq!(slimes_awake(&w, run), pack);

    w.ticks(run, 1);
    // Half as many again, as far as the list has places for them.
    assert_eq!(
        slimes_awake(&w, run),
        (pack * (100 + SURGE_PERCENT) / 100).min(MASTER)
    );
    assert_eq!(ticks_dead(&mut w, run, NEAR), RESPAWN_TICKS as u32 / 2);
}

#[test]
fn a_hoarder_wakes_once_a_minute_far_from_where_heroes_start() {
    for room in [RoomSize::Duel, RoomSize::Squad, RoomSize::Full] {
        let mut w = World::new();
        let run = w.play(room, &[Keypair::new()]);
        w.ticks(run, HOARDER_TICKS);
        assert_eq!(w.monsters(run).list[HOARDER].health, 0);

        w.ticks(run, 1);
        let hoarder = w.monsters(run).list[HOARDER];
        assert_eq!(
            (hoarder.kind, hoarder.health),
            (Kind::Hoarder, HOARDER_HEALTH)
        );
        let (map, at) = (first_map(room), (hoarder.x, hoarder.y));
        assert!(map.lairs().contains(&at));
        assert!((0..room.seats()).all(|seat| steps(at, map.spawn(seat)) >= HOARDER_DISTANCE));
        assert!(map.from_gate(at.0, at.1) >= WAKE_DISTANCE);
    }
}

#[test]
fn no_hoarder_wakes_once_the_gate_is_open() {
    let (mut w, _, run) = alone();
    let gate = w.run(run).gate_tick();
    assert!(HOARDER_TICKS < gate && gate < 2 * HOARDER_TICKS);
    w.ticks(run, HOARDER_TICKS + 1);
    w.set_monsters(run, |monsters| monsters.list[HOARDER].health = 0);
    w.ticks(run, HOARDER_TICKS + 1);
    assert_eq!(w.monsters(run).list[HOARDER].health, 0);
}

/// The fragments a hero holds, of all colours.
fn fragments(w: &World, run: Pubkey, who: &Keypair) -> u8 {
    w.player(run, who).fragments.iter().sum()
}

#[test]
fn a_hoarder_spills_a_fragment_at_every_third_of_its_health() {
    let (mut w, host, run) = slime_at_their_feet();
    at_their_feet(&mut w, run, HOARDER, Kind::Hoarder, HOARDER_HEALTH);
    for hits in 1..=HOARDER_HEALTH {
        // Back in front of the hero: a hit throws it a tile away.
        w.set_monsters(run, |monsters| {
            (monsters.list[HOARDER].x, monsters.list[HOARDER].y) = (8, 4);
            monsters.damage[0] = 0;
        });
        swing(&mut w, run, &host, Direction::Down).unwrap();
        assert_eq!(fragments(&w, run, &host), hits / 3);
    }
    // Dead, it leaves the dust of one slime and does not come back by itself.
    assert_eq!(w.monsters(run).list[HOARDER].health, 0);
    assert_eq!(
        w.player(run, &host).pouch(),
        PURSE * SLIME_DROP_PERCENT / 100
    );
    w.ticks(run, RESPAWN_TICKS as u32 + 1);
    assert_eq!(w.monsters(run).list[HOARDER].health, 0);
}

#[test]
fn a_strong_hero_loses_none_of_a_hoarders_fragments() {
    let (mut w, host, run) = slime_at_their_feet();
    at_their_feet(&mut w, run, HOARDER, Kind::Hoarder, HOARDER_HEALTH);
    let until = w.slot() + 100_000;
    w.set_player(run, &host, |player| player.strong_until_slot = until);
    // Two at a blow: nine, seven, five, three, one, none.
    for left in [7, 5, 3, 1, 0] {
        w.set_monsters(run, |monsters| {
            (monsters.list[HOARDER].x, monsters.list[HOARDER].y) = (8, 4);
            monsters.damage[0] = 0;
        });
        swing(&mut w, run, &host, Direction::Down).unwrap();
        assert_eq!(w.monsters(run).list[HOARDER].health, left);
        assert_eq!(fragments(&w, run, &host), (HOARDER_HEALTH - left) / 3);
    }
}

/// Kills a slime at the hero's feet, `kills` times over.
fn slaughter(w: &mut World, run: Pubkey, who: &Keypair, kills: u32) {
    for _ in 0..kills {
        at_their_feet(w, run, NEAR, Kind::Slime, 1);
        swing(w, run, who, Direction::Down).unwrap();
    }
}

#[test]
fn every_other_slime_leaves_a_fragment_of_any_colour() {
    let (mut w, host, run) = slime_at_their_feet();
    slaughter(&mut w, run, &host, 60);
    let held = w.player(run, &host).fragments;
    let all: u8 = held.iter().sum();
    assert!((15..=45).contains(&all), "{all} from 60 kills");
    assert!(held.iter().all(|&colour| colour >= 2), "{held:?}");
}

#[test]
fn now_and_then_a_kill_gives_a_hurt_hero_half_a_heart_back() {
    let (mut w, host, run) = slime_at_their_feet();
    w.set_monsters(run, |monsters| monsters.damage[0] = 30);
    let mut kills = 0;
    while w.monsters(run).damage[0] == 30 {
        slaughter(&mut w, run, &host, 1);
        w.set_monsters(run, |monsters| {
            monsters.damage[0] = monsters.damage[0].min(30)
        });
        kills += 1;
        assert!(kills < 80, "no heart in 80 kills");
    }
    assert_eq!(w.monsters(run).damage[0], 30 - HEART_HEAL);
    assert_eq!(w.player(run, &host).next_heart_slot, w.slot() + HEART_SLOTS);

    // No second one for a while, however many die.
    slaughter(&mut w, run, &host, 40);
    assert!(w.monsters(run).damage[0] >= 30 - HEART_HEAL);
    let wounds = w.monsters(run).damage[0];
    w.wait_slots(HEART_SLOTS);
    w.catch_up(run);
    w.set_monsters(run, |monsters| monsters.damage[0] = wounds);
    let mut later = 0;
    while w.monsters(run).damage[0] >= wounds {
        w.set_monsters(run, |monsters| monsters.damage[0] = wounds);
        slaughter(&mut w, run, &host, 1);
        later += 1;
        assert!(later < 80, "no second heart in 80 kills");
    }
    assert_eq!(w.monsters(run).damage[0], wounds - HEART_HEAL);
}

#[test]
fn a_whole_hero_gets_no_heart() {
    let (mut w, host, run) = slime_at_their_feet();
    for _ in 0..40 {
        w.set_monsters(run, |monsters| monsters.damage[0] = 0);
        slaughter(&mut w, run, &host, 1);
    }
    assert_eq!(w.player(run, &host).next_heart_slot, 0);
}

/// The most a tick ever has to do: a full room after the surge with the
/// Mintmaster awake and an imp out for every hero, a late call, and half
/// the pack waking in it.
#[test]
fn a_late_tick_after_the_surge_fits_the_budget() {
    let mut w = World::new();
    let everyone: Vec<_> = (0..8).map(|_| Keypair::new()).collect();
    let run = w.play(RoomSize::Full, &everyone);
    for who in &everyone {
        w.set_player(run, who, |player| player.borrowed = PURSE);
    }
    w.set_monsters(run, |monsters| {
        monsters.health = [u16::MAX; 8];
        monsters.master_at = 1;
    });
    let gate = w.run(run).gate_tick();
    w.ticks(run, gate + IMP_AFTER_GATE_TICKS + 1);
    // The surge fills the list up to the Mintmaster's place and the imps'.
    let pack = slimes_awake(&w, run);
    assert_eq!(pack, IMPS + everyone.len());

    w.set_monsters(run, |monsters| {
        for slime in monsters.list[..IMPS].iter_mut().step_by(2) {
            (slime.health, slime.wait) = (0, 1);
        }
    });
    w.wait_slots(MAX_TICKS_PER_CALL as u64 * TICK_SLOTS);
    w.tick(run).unwrap();
    assert_eq!(slimes_awake(&w, run), pack);
    assert!(w.last_cost < 170_000, "{} units", w.last_cost);
}
