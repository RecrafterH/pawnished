mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, Spell, MASTER},
        ABILITY_SECONDS, CALM_TICKS, DASH_TILES, FROST_TICKS, GUARD_TICKS, PANIC_TICKS, PLAYER_HIT,
        PURSE_TICKS, SLIME_HEALTH, SLIME_HIT, SLIME_WINDUP_TICKS, SLOTS_PER_SECOND, SNARE_TICKS,
    },
    Direction::{Down, Left, Right, Up},
};

/// Open floor on the squad map, below the coin press: the hero stands here
/// and looks right along a row that is free for five tiles and more. No
/// slime of the line-up is near enough to notice them.
const HERE: (u8, u8) = (21, 25);

fn ahead(tiles: u8) -> (u8, u8) {
    (HERE.0 + tiles, HERE.1)
}

/// One hero of this kind on `HERE`, the calm over.
fn hero(hero: Hero) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    w.ticks(run, CALM_TICKS);
    w.set_player(run, &host, |player| player.hero = hero);
    w.place(run, &host, HERE);
    (w, host, run)
}

/// Puts slime `i` of the pack on a tile, looking left at the hero, with
/// nowhere it wants to go back to.
fn put_slime(w: &mut World, run: Pubkey, i: usize, (x, y): (u8, u8)) {
    w.set_monsters(run, |monsters| {
        monsters.list[i] = Monster {
            kind: Kind::Slime,
            x,
            y,
            health: SLIME_HEALTH,
            facing: Left,
            ..Default::default()
        };
    });
}

fn monster(w: &World, run: Pubkey, i: usize) -> Monster {
    w.monsters(run).list[i]
}

#[test]
fn the_squad_map_is_open_where_the_tests_stand() {
    let (w, host, run) = hero(Hero::Wren);
    let open = w
        .monsters(run)
        .walkable(first_map(RoomSize::Squad), HERE, 1);
    assert_eq!(open.len(), 5);
    assert_eq!(position(&w, run, &host), HERE);
}

#[test]
fn garricks_shield_throws_a_monster_back_and_keeps_blows_off() {
    let (mut w, host, run) = hero(Hero::Garrick);
    put_slime(&mut w, run, 0, ahead(1));
    ability(&mut w, run, &host, Right).unwrap();

    let slime = monster(&w, run, 0);
    assert_eq!((slime.x, slime.y), ahead(3));
    assert_eq!(slime.health, SLIME_HEALTH - 1);
    let monsters = w.monsters(run);
    assert_eq!(monsters.guarded_until[0], monsters.ticks + GUARD_TICKS);

    // A pounce that lands while it is up does nothing.
    w.set_monsters(run, |monsters| {
        let slime = &mut monsters.list[0];
        (slime.x, slime.y) = ahead(1);
        (slime.aim, slime.wait) = (Some(Left), 1);
    });
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).damage[0], 0);

    // The next one, after it has come down, hurts as ever.
    w.set_monsters(run, |monsters| {
        let slime = &mut monsters.list[0];
        (slime.x, slime.y) = ahead(1);
        (slime.aim, slime.wait) = (Some(Left), GUARD_TICKS as u8);
    });
    w.ticks(run, GUARD_TICKS);
    assert_eq!(w.monsters(run).damage[0], SLIME_HIT);
}

#[test]
fn garricks_shield_stops_another_heros_blow() {
    let mut w = World::new();
    let [garrick, rival] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[garrick.insecure_clone(), rival.insecure_clone()],
    );
    w.ticks(run, CALM_TICKS);
    w.set_player(run, &garrick, |player| player.hero = Hero::Garrick);
    w.place(run, &garrick, (4, 23));
    w.place(run, &rival, (5, 23));

    ability(&mut w, run, &garrick, Right).unwrap();
    swing(&mut w, run, &rival, Left).unwrap();
    assert_eq!(w.monsters(run).damage[0], 0);

    w.ticks(run, GUARD_TICKS);
    swing(&mut w, run, &rival, Left).unwrap();
    assert_eq!(w.monsters(run).damage[0], PLAYER_HIT);
}

#[test]
fn wren_dashes_two_tiles_and_stops_at_what_is_in_her_way() {
    let (mut w, host, run) = hero(Hero::Wren);
    ability(&mut w, run, &host, Right).unwrap();
    assert_eq!(position(&w, run, &host), ahead(DASH_TILES));
    let monsters = w.monsters(run);
    assert_eq!(monsters.guarded_until[0], monsters.ticks + GUARD_TICKS);

    // A monster one tile on leaves her a single step.
    w.set_player(run, &host, |player| player.ability_slot = 0);
    put_slime(&mut w, run, 0, ahead(4));
    ability(&mut w, run, &host, Right).unwrap();
    assert_eq!(position(&w, run, &host), ahead(3));
}

#[test]
fn oswins_bomb_bursts_around_the_first_monster_in_its_way() {
    let (mut w, host, run) = hero(Hero::Oswin);
    put_slime(&mut w, run, 0, ahead(3));
    // Beside where it bursts, at a corner, and one tile too far.
    put_slime(&mut w, run, 1, (HERE.0 + 4, HERE.1 + 1));
    put_slime(&mut w, run, 2, ahead(5));
    ability(&mut w, run, &host, Right).unwrap();

    for i in [0, 1] {
        let slime = monster(&w, run, i);
        assert_eq!(slime.health, SLIME_HEALTH - 1);
        assert_eq!(
            (slime.spell, slime.spell_ticks),
            (Spell::Slowed, FROST_TICKS)
        );
    }
    let spared = monster(&w, run, 2);
    assert_eq!((spared.health, spared.spell_ticks), (SLIME_HEALTH, 0));
}

#[test]
fn a_slowed_monster_takes_twice_as_long_over_a_step() {
    let (mut w, _, run) = hero(Hero::Oswin);
    // Both four steps from the hero, where a slime just notices them.
    put_slime(&mut w, run, 0, ahead(4));
    put_slime(&mut w, run, 1, (HERE.0 - 3, HERE.1 - 1));
    w.set_monsters(run, |monsters| {
        (monsters.list[0].spell, monsters.list[0].spell_ticks) = (Spell::Slowed, 4);
    });
    w.ticks(run, 4);
    let gap = |i: usize| {
        let (x, y) = slime(&w, run, i);
        x.abs_diff(HERE.0) + y.abs_diff(HERE.1)
    };
    assert_eq!((gap(0), gap(1)), (3, 2));
    assert_eq!(monster(&w, run, 0).spell_ticks, 0);
}

#[test]
fn brannocs_crack_runs_through_three_tiles() {
    let (mut w, host, run) = hero(Hero::Brannoc);
    put_slime(&mut w, run, 0, ahead(1));
    put_slime(&mut w, run, 1, ahead(3));
    put_slime(&mut w, run, 2, ahead(4));
    ability(&mut w, run, &host, Right).unwrap();

    assert_eq!(monster(&w, run, 0).health, SLIME_HEALTH - 1);
    assert_eq!(monster(&w, run, 1).health, SLIME_HEALTH - 1);
    assert_eq!(monster(&w, run, 2).health, SLIME_HEALTH);
    // Nothing is thrown back by it.
    assert_eq!(slime(&w, run, 0), ahead(1));
}

#[test]
fn sylvaes_vines_hold_a_monster_still() {
    let (mut w, host, run) = hero(Hero::Sylvae);
    put_slime(&mut w, run, 0, ahead(2));
    w.set_monsters(run, |monsters| {
        (monsters.list[0].aim, monsters.list[0].wait) = (Some(Left), 1);
    });
    ability(&mut w, run, &host, Right).unwrap();
    assert_eq!(monster(&w, run, 0).spell, Spell::Held);

    // Its pounce was a tick away, and stays there until the vines let go.
    w.ticks(run, SNARE_TICKS as u32);
    assert_eq!(slime(&w, run, 0), ahead(2));
    assert_eq!(w.monsters(run).damage[0], 0);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).damage[0], SLIME_HIT);
}

#[test]
fn vines_that_catch_nothing_are_not_spent() {
    let (mut w, host, run) = hero(Hero::Sylvae);
    fails_with(ability(&mut w, run, &host, Right), "Missed");
    assert_eq!(w.player(run, &host).ability_slot, 0);
}

#[test]
fn kestrel_steps_behind_a_monster_and_strikes_it() {
    let (mut w, host, run) = hero(Hero::Kestrel);
    put_slime(&mut w, run, 0, ahead(2));
    ability(&mut w, run, &host, Up).unwrap();

    assert_eq!(position(&w, run, &host), ahead(3));
    assert_eq!(monster(&w, run, 0).health, SLIME_HEALTH - 1);
}

#[test]
fn kestrel_gets_behind_a_safeback_too() {
    let (mut w, host, run) = hero(Hero::Kestrel);
    put_slime(&mut w, run, 0, ahead(1));
    w.set_monsters(run, |monsters| monsters.list[0].kind = Kind::Safeback);
    let before = monster(&w, run, 0).health;
    ability(&mut w, run, &host, Right).unwrap();
    assert_eq!(monster(&w, run, 0).health, before - 1);
}

#[test]
fn kestrel_only_dashes_when_no_monster_is_near() {
    let (mut w, host, run) = hero(Hero::Kestrel);
    // Too far to step behind.
    put_slime(&mut w, run, 0, ahead(5));
    ability(&mut w, run, &host, Left).unwrap();
    assert_eq!(position(&w, run, &host), (HERE.0 - DASH_TILES, HERE.1));
    assert_eq!(w.monsters(run).guarded_until[0], 0);
}

#[test]
fn kestrel_does_not_step_through_a_wall() {
    let (mut w, host, run) = hero(Hero::Kestrel);
    // The slime has its back to the wall under the press, so there is
    // nowhere behind it to land.
    let map = first_map(RoomSize::Squad);
    assert!(map.is_wall(HERE.0 + 1, HERE.1 - 2));
    w.place(run, &host, (HERE.0, HERE.1 - 1));
    put_slime(&mut w, run, 0, (HERE.0 + 1, HERE.1 - 1));
    w.set_monsters(run, |monsters| monsters.list[0].facing = Down);
    ability(&mut w, run, &host, Left).unwrap();

    assert_eq!(position(&w, run, &host), (HERE.0 - DASH_TILES, HERE.1 - 1));
    assert_eq!(monster(&w, run, 0).health, SLIME_HEALTH);
}

#[test]
fn pells_pipes_send_monsters_running() {
    let (mut w, host, run) = hero(Hero::Pell);
    put_slime(&mut w, run, 0, ahead(2));
    put_slime(&mut w, run, 1, ahead(5));
    w.set_monsters(run, |monsters| {
        (monsters.list[0].aim, monsters.list[0].wait) = (Some(Left), 1);
    });
    ability(&mut w, run, &host, Right).unwrap();

    let scared = monster(&w, run, 0);
    assert_eq!(
        (scared.spell, scared.spell_ticks),
        (Spell::Scared, PANIC_TICKS)
    );
    assert_eq!(scared.aim, None);
    assert_eq!(monster(&w, run, 1).spell_ticks, 0);

    w.ticks(run, PANIC_TICKS as u32);
    let (x, y) = slime(&w, run, 0);
    assert!(x.abs_diff(HERE.0) + y.abs_diff(HERE.1) > 2);
    assert_eq!(w.monsters(run).damage[0], 0);
}

#[test]
fn mags_purse_draws_the_monsters_to_it() {
    let (mut w, host, run) = hero(Hero::Mags);
    ability(&mut w, run, &host, Right).unwrap();
    let lure = w.monsters(run).lure;
    assert_eq!((lure.x, lure.y), ahead(3));
    assert_eq!(lure.until, w.monsters(run).ticks + PURSE_TICKS);

    // One right above the hero goes for the purse instead.
    put_slime(&mut w, run, 0, (HERE.0, HERE.1 - 1));
    w.ticks(run, PURSE_TICKS - 1);
    let fooled = monster(&w, run, 0);
    assert_eq!(fooled.aim, None);
    assert!(fooled.x > HERE.0, "it is on ({}, {})", fooled.x, fooled.y);
    assert_eq!(w.monsters(run).damage[0], 0);

    // Then it knows better.
    w.ticks(run, 1 + 4 * SLIME_WINDUP_TICKS as u32);
    assert!(monster(&w, run, 0).aim.is_some() || w.monsters(run).damage[0] > 0);
}

#[test]
fn a_purse_needs_room_to_land() {
    let (mut w, host, run) = hero(Hero::Mags);
    put_slime(&mut w, run, 0, ahead(1));
    fails_with(ability(&mut w, run, &host, Right), "Blocked");
}

#[test]
fn an_ability_rests_before_it_is_ready_again() {
    let (mut w, host, run) = hero(Hero::Brannoc);
    ability(&mut w, run, &host, Right).unwrap();
    fails_with(ability(&mut w, run, &host, Right), "AbilityResting");

    w.wait_slots(ABILITY_SECONDS * SLOTS_PER_SECOND);
    ability(&mut w, run, &host, Right).unwrap();
}

#[test]
fn the_big_ones_shake_a_spell_off() {
    let (mut w, host, run) = hero(Hero::Pell);
    w.set_monsters(run, |monsters| {
        monsters.list[MASTER] = Monster {
            kind: Kind::Mintmaster,
            x: HERE.0 + 2,
            y: HERE.1,
            health: 30,
            ..Default::default()
        };
    });
    ability(&mut w, run, &host, Right).unwrap();
    assert_eq!(monster(&w, run, MASTER).spell_ticks, 0);
}

#[test]
fn an_ability_that_kills_pays_like_a_swing() {
    let (mut w, host, run) = hero(Hero::Brannoc);
    put_slime(&mut w, run, 0, ahead(2));
    w.set_monsters(run, |monsters| monsters.list[0].health = 1);
    ability(&mut w, run, &host, Right).unwrap();
    assert_eq!(monster(&w, run, 0).health, 0);
    assert!(w.player(run, &host).pouch() > 0);
}

#[test]
fn the_heaviest_abilities_fit_a_plain_call() {
    // Oswin's bomb over a full square of monsters, in a late and busy tick.
    let (mut w, host, run) = hero(Hero::Oswin);
    let mut i = 0;
    for dx in 2..=4 {
        for dy in [-1i8, 0, 1] {
            let y = (HERE.1 as i8 + dy) as u8;
            if !w
                .monsters(run)
                .is_solid(first_map(RoomSize::Squad), HERE.0 + dx, y)
            {
                put_slime(&mut w, run, i, (HERE.0 + dx, y));
                i += 1;
            }
        }
    }
    ability(&mut w, run, &host, Right).unwrap();
    assert!(w.last_cost < 200_000, "the bomb took {} units", w.last_cost);

    // Kestrel's way around a monster at the edge of her sight.
    let (mut w, host, run) = hero(Hero::Kestrel);
    put_slime(&mut w, run, 0, ahead(3));
    ability(&mut w, run, &host, Right).unwrap();
    assert_eq!(position(&w, run, &host), ahead(4));
    assert!(w.last_cost < 200_000, "the step took {} units", w.last_cost);
    println!("COST step {}", w.last_cost);
}
