mod common;

use {
    common::*,
    pawnished::{
        map::Map,
        monsters::{Kind, Monster, MASTER},
        ARMOURED_HEALTH, ARMOURED_REST_TICKS, CALM_TICKS, DRAGON_HIT, DRAGON_REACH,
        DRAGON_REST_TICKS, DRAGON_WINDUP_TICKS, GOLEM_HEALTH, GOLEM_HIT, GOLEM_REACH,
        GOLEM_WINDUP_TICKS, HOOK_REACH, MASTER_BLANKS, PINCH_PERCENT, SCALD_HIT,
        SLIME_WINDUP_TICKS, WYRMLING_HEALTH, WYRMLING_HIT, WYRMLING_REACH, WYRMLING_REST_TICKS,
    },
    Direction::{Left, Right},
};

/// A tile on a long row of open floor on the squad map of the Old Mint.
/// The rows above and below are open too where the heroes of these tests
/// stand.
const HERE: (u8, u8) = (12, 24);
/// The place in the list the tests put their monster in.
const IT: usize = 0;

/// Two heroes no blow fells, the calm over, and on the open row the only
/// monster about. What a monster of the Hoard does is the same under the
/// Old Mint, where the tests know the floor.
fn facing(kind: Kind, health: u8) -> (World, [Keypair; 2], Pubkey) {
    let mut w = World::new();
    let heroes = [Keypair::new(), Keypair::new()];
    let run = w.play(
        RoomSize::Squad,
        &heroes.each_ref().map(Keypair::insecure_clone),
    );
    w.ticks(run, CALM_TICKS);
    w.set_monsters(run, |monsters| {
        monsters.health = [u16::MAX; 8];
        for monster in &mut monsters.list {
            (monster.health, monster.wait) = (0, u8::MAX);
        }
        monsters.list[IT] = Monster {
            kind,
            x: HERE.0,
            y: HERE.1,
            health,
            ..Default::default()
        };
    });
    (w, heroes, run)
}

/// The tile right outside the Dragon's body on one side of him.
fn beside(dragon: (u8, u8), side: Direction) -> (u8, u8) {
    let (x, y) = side.from(dragon.0, dragon.1);
    side.from(x, y)
}

fn it(w: &World, run: Pubkey) -> Monster {
    w.monsters(run).list[IT]
}

/// A run in the Hoard, on a squad map as the oracle drew it, with a hero no
/// blow fells.
fn in_the_hoard() -> (World, Keypair, Pubkey) {
    let mut w = World::new();
    w.dungeon = Dungeon::Hoard;
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Squad, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| monsters.health[0] = u16::MAX);
    (w, host, run)
}

/// The Dragon awake where the map has him, with nothing else alive, and the
/// hero on a free tile at the edge of him, from where `toward` is the way
/// to him.
fn before_the_dragon(health: u8) -> (World, Keypair, Pubkey, Direction) {
    let (mut w, host, run) = in_the_hoard();
    w.ticks(run, CALM_TICKS);
    let map = Map::of(&w.run(run));
    let lair = map.press();
    let toward = Direction::ALL
        .into_iter()
        .find(|way| {
            let (x, y) = beside(lair, way.opposite());
            !map.is_wall(x, y)
        })
        .unwrap();
    w.place(run, &host, beside(lair, toward.opposite()));
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            (monster.health, monster.wait) = (0, u8::MAX);
        }
        monsters.list[MASTER] = Monster {
            kind: Kind::Dragon,
            x: lair.0,
            y: lair.1,
            health,
            ..Default::default()
        };
    });
    (w, host, run, toward)
}

#[test]
fn a_wyrmling_s_fire_burns_everyone_down_its_line() {
    let (mut w, [near, far], run) = facing(Kind::Wyrmling, WYRMLING_HEALTH);
    w.place(run, &near, (HERE.0 + 1, HERE.1));
    w.place(run, &far, (HERE.0 + WYRMLING_REACH, HERE.1));
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));

    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    let wyrmling = it(&w, run);
    assert_eq!(w.monsters(run).damage[..2], [WYRMLING_HIT; 2]);
    // It breathes from where it stands.
    assert_eq!((wyrmling.x, wyrmling.y), HERE);
    assert_eq!((wyrmling.aim, wyrmling.wait), (None, WYRMLING_REST_TICKS));
}

#[test]
fn its_fire_ends_where_its_reach_does() {
    let (mut w, [near, far], run) = facing(Kind::Wyrmling, WYRMLING_HEALTH);
    w.place(run, &near, (HERE.0 + 1, HERE.1));
    w.place(run, &far, (HERE.0 + WYRMLING_REACH + 1, HERE.1));
    w.ticks(run, 1 + SLIME_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[..2], [WYRMLING_HIT, 0]);
}

#[test]
fn a_gold_golem_breaks_the_floor_in_a_cross() {
    let (mut w, [ahead, above], run) = facing(Kind::Golem, GOLEM_HEALTH);
    w.place(run, &ahead, (HERE.0 + GOLEM_REACH, HERE.1));
    w.place(run, &above, (HERE.0, HERE.1 - 1));
    w.ticks(run, 1);
    assert_eq!(it(&w, run).wait, GOLEM_WINDUP_TICKS);

    w.ticks(run, GOLEM_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[..2], [GOLEM_HIT; 2]);
}

#[test]
fn whoever_stands_between_the_arms_of_the_cross_is_missed() {
    let (mut w, [ahead, aside], run) = facing(Kind::Golem, GOLEM_HEALTH);
    w.place(run, &ahead, (HERE.0 + 1, HERE.1));
    w.place(run, &aside, (HERE.0 + 1, HERE.1 + 1));
    w.ticks(run, 1 + GOLEM_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[..2], [GOLEM_HIT, 0]);
}

#[test]
fn an_armoured_imp_hooks_a_purse_from_five_tiles_off() {
    let (mut w, [host, other], run) = facing(Kind::Armoured, ARMOURED_HEALTH);
    w.place(run, &host, (HERE.0 + HOOK_REACH, HERE.1));
    // Out of everyone's sight, up the open row.
    w.place(run, &other, (HERE.0 + HOOK_REACH, HERE.1 - 1));
    w.set_monsters(run, |monsters| monsters.shaded_until[1] = u32::MAX);
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));

    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    let monsters = w.monsters(run);
    assert_eq!(monsters.stolen[0], PURSE * PINCH_PERCENT / 100);
    assert_eq!(monsters.list[IT].robbed, Some(0));
    assert_eq!(monsters.list[IT].wait, ARMOURED_REST_TICKS);
    assert_eq!(monsters.damage[0], 0);

    // The coins are theirs again with the blow that fells it.
    w.set_monsters(run, |monsters| monsters.list[IT].health = 1);
    w.place(run, &host, (HERE.0 + 1, HERE.1));
    swing(&mut w, run, &host, Left).unwrap();
    let monsters = w.monsters(run);
    assert_eq!((monsters.list[IT].health, monsters.stolen[0]), (0, 0));
}

#[test]
fn the_dragon_s_fire_is_three_lines_wide() {
    let (mut w, [ahead, beside], run) = facing(Kind::Dragon, 30);
    w.place(run, &ahead, (HERE.0 + DRAGON_REACH, HERE.1));
    w.place(run, &beside, (HERE.0 + 2, HERE.1 + 1));
    // He has eyes for the one ahead only.
    w.set_monsters(run, |monsters| monsters.shaded_until[1] = u32::MAX);
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));
    assert_eq!(it(&w, run).wait, DRAGON_WINDUP_TICKS);

    w.ticks(run, DRAGON_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[..2], [DRAGON_HIT; 2]);
    assert_eq!(it(&w, run).wait, DRAGON_REST_TICKS);
}

#[test]
fn two_steps_aside_are_out_of_the_dragon_s_fire() {
    let (mut w, [ahead, other], run) = facing(Kind::Dragon, 30);
    w.place(run, &ahead, (HERE.0 + 3, HERE.1));
    // Right below him: his fire goes ahead.
    w.place(run, &other, (HERE.0, HERE.1 + 2));
    w.set_monsters(run, |monsters| monsters.shaded_until[1] = u32::MAX);
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));
    w.place(run, &ahead, (HERE.0 + 3, HERE.1 - 2));
    w.ticks(run, DRAGON_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[..2], [0, 0]);
}

#[test]
fn the_hoard_has_a_pack_of_its_own_on_a_map_of_its_own() {
    let (w, host, run) = in_the_hoard();
    let state = w.run(run);
    assert_eq!(state.dungeon, Dungeon::Hoard);
    let map = Map::of(&state);
    assert_eq!(position(&w, run, &host), map.spawn(0));

    let monsters = w.monsters(run);
    let pack = &monsters.list[..map.slimes()];
    let count = |kind: Kind| pack.iter().filter(|m| m.kind == kind).count();
    // Twenty-two wait on a squad map, and no slime among them.
    assert_eq!(
        [Kind::Armoured, Kind::Golem, Kind::Wyrmling, Kind::Slime].map(count),
        [9, 6, 7, 0]
    );
    assert!(pack.iter().all(|m| map.lairs().contains(&(m.x, m.y))));
    // No moon rises underground.
    assert_eq!(monsters.moon_at, 0);
}

#[test]
fn the_dragon_wakes_on_his_hoard_once_the_gate_is_open() {
    let (mut w, _, run) = in_the_hoard();
    let state = w.run(run);
    w.ticks(run, state.gate_tick() + 1);
    let at = w.monsters(run).master_at;
    assert!(at > state.gate_tick());
    assert_eq!(w.monsters(run).list[MASTER].health, 0);

    w.ticks(run, at - w.monsters(run).ticks + 1);
    let dragon = w.monsters(run).list[MASTER];
    assert_eq!(dragon.kind, Kind::Dragon);
    assert_eq!(dragon.health, RoomSize::Squad.master_health());
    assert_eq!((dragon.x, dragon.y), Map::of(&state).press());
}

#[test]
fn the_dragon_takes_aim_down_any_line_of_his_fire_and_stays_on_his_gold() {
    let (mut w, [aside, far], run) = facing(Kind::Dragon, 30);
    // One line off the middle of him, and the other out of his reach.
    w.place(run, &aside, (HERE.0 + 4, HERE.1 - 1));
    w.place(run, &far, (HERE.0 + DRAGON_REACH + 1, HERE.1 - 1));
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));

    w.ticks(run, DRAGON_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[..2], [DRAGON_HIT, 0]);

    // With nobody in a line he waits where he is.
    w.place(run, &aside, (HERE.0 + 2, HERE.1 - 2));
    w.ticks(run, 40);
    let dragon = it(&w, run);
    assert_eq!((dragon.x, dragon.y, dragon.aim), (HERE.0, HERE.1, None));
}

#[test]
fn nobody_walks_into_the_dragon_asleep_or_awake() {
    let (mut w, host, run, toward) = before_the_dragon(30);
    let from = position(&w, run, &host);
    let number = ready(&mut w, run, &host);
    assert!(w.step(run, &host, toward, number).is_err());
    assert_eq!(position(&w, run, &host), from);

    // Before he wakes he lies on the same floor.
    w.set_monsters(run, |monsters| monsters.list[MASTER] = Monster::default());
    assert!(w.step(run, &host, toward, number).is_err());
}

#[test]
fn a_sweep_across_the_dragon_is_one_blow() {
    let (mut w, host, run, toward) = before_the_dragon(30);
    // Brannoc's axe takes three tiles, and all three are the Dragon.
    w.set_player(run, &host, |player| player.hero = Hero::Brannoc);
    swing(&mut w, run, &host, toward).unwrap();
    assert_eq!(w.monsters(run).list[MASTER].health, 29);
}

#[test]
fn at_every_third_the_dragon_s_eggs_hatch_wyrmlings() {
    let health = RoomSize::Squad.master_health();
    let (mut w, host, run, toward) = before_the_dragon(health - health / 3 + 1);
    swing(&mut w, run, &host, toward).unwrap();

    let monsters = w.monsters(run);
    let dragon = monsters.list[MASTER];
    let hatched: Vec<_> = monsters.list[..MASTER]
        .iter()
        .filter(|m| m.health > 0)
        .collect();
    assert_eq!(hatched.len(), MASTER_BLANKS);
    for wyrmling in hatched {
        assert_eq!(
            (wyrmling.kind, wyrmling.health),
            (Kind::Wyrmling, WYRMLING_HEALTH)
        );
        assert_eq!(
            wyrmling.x.abs_diff(dragon.x) + wyrmling.y.abs_diff(dragon.y),
            2
        );
    }
}

#[test]
fn the_blow_that_fells_the_dragon_leaves_his_scale() {
    let (mut w, host, run, toward) = before_the_dragon(1);
    // In half the runs the draw gives him his blade to leave.
    w.set_monsters(run, |monsters| monsters.leaves = Gear::Scale);
    swing(&mut w, run, &host, toward).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::Scale);
    assert_eq!(Gear::Scale.slot(), None);
}

#[test]
fn the_gate_stands_where_the_oracle_put_it() {
    for dungeon in [Dungeon::OldMint, Dungeon::Blackwood, Dungeon::Hoard] {
        for (room, places) in [
            (RoomSize::Solo, 2),
            (RoomSize::Squad, 2),
            (RoomSize::Full, 4),
        ] {
            let maps = Map::layouts(dungeon, room);
            for drawn in maps.chunks(places) {
                // The same floor each time, with the gate somewhere else.
                let gates: Vec<_> = drawn.iter().map(gate_of).collect();
                for (i, map) in drawn.iter().enumerate() {
                    let (x, y) = gates[i];
                    assert!(map.at_gate(x, y));
                    // Its doorway is wall, and nobody leaves by another.
                    assert!(map.is_wall(x, y - 1));
                    for (other, &(x, y)) in gates.iter().enumerate() {
                        assert_eq!(map.at_gate(x, y), other == i, "{dungeon:?} {room:?}");
                        assert_eq!(map.is_wall(x, y - 1), other == i);
                    }
                }
            }
        }
    }
}

#[test]
fn a_hero_leaves_by_the_gate_of_the_map_that_was_drawn() {
    let mut w = World::new();
    w.as_drawn = true;
    let mut seen = [false; 2];
    for _ in 0..12 {
        let host = Keypair::new();
        let run = w.play_as_drawn(RoomSize::Solo, &[host.insecure_clone()]);
        let state = w.run(run);
        let maps = Map::layouts(state.dungeon, state.room);
        let (map, first) = (Map::of(&state), &maps[state.layout as usize / 2 * 2]);
        seen[state.layout as usize % 2] = true;
        w.set_monsters(run, |monsters| monsters.health[0] = u16::MAX);
        w.svm.warp_to_slot(state.gate_opens_at_slot());
        w.catch_up(run);

        // In front of the gate that is not there the way out is shut.
        if gate_of(map) != gate_of(first) {
            w.place(run, &host, gate_of(first));
            assert!(w.leave_run(run, &host, 0).is_err());
        }
        w.place(run, &host, gate_of(map));
        w.leave_run(run, &host, 0).unwrap();
        w.wait_slots(7);
    }
    assert_eq!(seen, [true; 2]);
}

#[test]
fn lava_burns_whoever_stands_in_it() {
    let mut w = World::new();
    w.dungeon = Dungeon::Hoard;
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            (monster.health, monster.wait) = (0, u8::MAX);
        }
    });
    let map = Map::of(&w.run(run));
    let tiles = || (0..=u8::MAX).flat_map(|y| (0..=u8::MAX).map(move |x| (x, y)));
    let Some(lava) = tiles().find(|&(x, y)| map.burns(x, y)) else {
        // One of the small maps has none.
        return;
    };
    let before = w.monsters(run).ticks;
    w.place(run, &host, lava);
    w.ticks(run, 3);
    let burnt = w.monsters(run);
    assert_eq!(burnt.damage[0], (burnt.ticks - before) as u16 * SCALD_HIT);

    // Out of it, it stops.
    w.place(run, &host, map.spawn(0));
    w.ticks(run, 3);
    assert_eq!(w.monsters(run).damage[0], burnt.damage[0]);
}
