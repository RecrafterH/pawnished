mod common;

use {
    common::*,
    pawnished::{
        map::Map,
        monsters::{Kind, Monster, MASTER},
        ALPHA_HIT, ALPHA_REACH, CALM_TICKS, ENRAGED_REST_TICKS, ENRAGED_WINDUP_TICKS,
        MASTER_BLANKS, MOON_TICKS, PINCH_PERCENT, SLIME_WINDUP_TICKS, THORNLING_REACH, THORN_HIT,
        TICK_SLOTS, WEREWOLF_HEALTH, WEREWOLF_HIT, WEREWOLF_REACH, WEREWOLF_REST_TICKS,
        WEREWOLF_WINDUP_TICKS, WISP_BLINK_TICKS,
    },
    std::collections::HashSet,
    Direction::{Left, Right, Up},
};

/// A tile on a long row of open floor on the squad map of the Old Mint.
/// The row above is open too where the heroes of these tests stand.
const HERE: (u8, u8) = (12, 24);
/// The place in the list the tests put their monster in.
const IT: usize = 0;

/// One hero on the open row, the calm over, and `gap` steps to their left
/// the only monster about. What a monster of Blackwood does is the same
/// under the Old Mint, where the tests know the floor.
fn facing(kind: Kind, health: u8, gap: u8) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    w.ticks(run, CALM_TICKS);
    w.place(run, &host, (HERE.0 + gap, HERE.1));
    w.set_monsters(run, |monsters| {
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
    (w, host, run)
}

fn it(w: &World, run: Pubkey) -> Monster {
    w.monsters(run).list[IT]
}

/// A run in Blackwood, on the first of its squad maps, with a hero no blow
/// fells.
fn in_blackwood() -> (World, Keypair, Pubkey) {
    let mut w = World::new();
    w.dungeon = Dungeon::Blackwood;
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Squad, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| monsters.health[0] = u16::MAX);
    (w, host, run)
}

/// The Alpha awake where the map has him, with nothing else alive, and the
/// hero on the free tile next to him, from where `toward` is the way to him.
fn before_the_alpha(health: u8) -> (World, Keypair, Pubkey, Direction) {
    let (mut w, host, run) = in_blackwood();
    w.ticks(run, CALM_TICKS);
    let map = Map::of(&w.run(run));
    let lair = map.press();
    let toward = Direction::ALL
        .into_iter()
        .find(|way| {
            let (x, y) = way.opposite().from(lair.0, lair.1);
            !map.is_wall(x, y)
        })
        .unwrap();
    w.place(run, &host, toward.opposite().from(lair.0, lair.1));
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            (monster.health, monster.wait) = (0, u8::MAX);
        }
        monsters.list[MASTER] = Monster {
            kind: Kind::Alpha,
            x: lair.0,
            y: lair.1,
            health,
            ..Default::default()
        };
    });
    (w, host, run, toward)
}

#[test]
fn a_werewolf_charges_down_a_line_and_stops_at_the_hero() {
    let (mut w, _, run) = facing(Kind::Werewolf, WEREWOLF_HEALTH, WEREWOLF_REACH);
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));
    assert_eq!(it(&w, run).wait, WEREWOLF_WINDUP_TICKS);

    w.ticks(run, WEREWOLF_WINDUP_TICKS as u32);
    let wolf = it(&w, run);
    assert_eq!(w.monsters(run).damage[0], WEREWOLF_HIT);
    assert_eq!((wolf.x, wolf.y), (HERE.0 + WEREWOLF_REACH - 1, HERE.1));
    assert_eq!((wolf.aim, wolf.wait), (None, WEREWOLF_REST_TICKS));
}

#[test]
fn whoever_steps_aside_is_missed_by_the_charge() {
    let (mut w, host, run) = facing(Kind::Werewolf, WEREWOLF_HEALTH, WEREWOLF_REACH);
    w.ticks(run, 1);
    step(&mut w, run, &host, Up);
    w.ticks(run, WEREWOLF_WINDUP_TICKS as u32);

    let wolf = it(&w, run);
    assert_eq!(w.monsters(run).damage[0], 0);
    assert_eq!((wolf.x, wolf.y), (HERE.0 + WEREWOLF_REACH, HERE.1));
}

#[test]
fn under_the_moon_a_werewolf_gives_less_warning_and_rests_less() {
    let (mut w, _, run) = facing(Kind::Werewolf, WEREWOLF_HEALTH, WEREWOLF_REACH);
    w.set_monsters(run, |monsters| monsters.moon_at = monsters.ticks);
    w.ticks(run, 1);
    assert_eq!(it(&w, run).wait, ENRAGED_WINDUP_TICKS);
    w.ticks(run, ENRAGED_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[0], WEREWOLF_HIT);
    assert_eq!(it(&w, run).wait, ENRAGED_REST_TICKS);
}

#[test]
fn the_moon_is_up_for_half_a_minute() {
    let (w, _, run) = alone();
    let mut monsters = w.monsters(run);
    // There is none under the Old Mint.
    assert_eq!(monsters.moon_at, 0);
    assert!(!monsters.moon_is_up());

    monsters.moon_at = 100;
    for (tick, up) in [
        (99, false),
        (100, true),
        (99 + MOON_TICKS, true),
        (100 + MOON_TICKS, false),
    ] {
        monsters.ticks = tick;
        assert_eq!(monsters.moon_is_up(), up, "at tick {tick}");
    }
}

#[test]
fn a_thornling_spits_down_its_line_and_stays_where_it_is() {
    let (mut w, _, run) = facing(Kind::Thornling, 2, THORNLING_REACH);
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));
    w.ticks(run, SLIME_WINDUP_TICKS as u32);

    let thornling = it(&w, run);
    assert_eq!(w.monsters(run).damage[0], THORN_HIT);
    assert_eq!((thornling.x, thornling.y), HERE);
}

#[test]
fn its_thorn_misses_whoever_has_left_the_line() {
    let (mut w, host, run) = facing(Kind::Thornling, 2, THORNLING_REACH - 1);
    w.ticks(run, 1);
    step(&mut w, run, &host, Up);
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[0], 0);
}

#[test]
fn a_wisp_is_at_the_hero_s_side_at_once_and_then_takes_their_coins() {
    let (mut w, host, run) = facing(Kind::Wisp, 1, 5);
    w.ticks(run, 1);
    let wisp = it(&w, run);
    assert_eq!((wisp.x, wisp.y), (HERE.0 + 4, HERE.1));
    assert_eq!((wisp.aim, wisp.wait), (None, WISP_BLINK_TICKS));

    // It hangs there for a moment, reaches out, and has them.
    w.ticks(run, WISP_BLINK_TICKS as u32);
    assert_eq!(it(&w, run).aim, Some(Right));
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    let monsters = w.monsters(run);
    assert_eq!(monsters.stolen[0], PURSE * PINCH_PERCENT / 100);
    assert_eq!(monsters.list[IT].robbed, Some(0));
    assert_eq!(monsters.damage[0], 0);

    // One hit puts it out, and the coins are theirs again.
    let wisp = it(&w, run);
    w.place(run, &host, (wisp.x + 1, wisp.y));
    swing(&mut w, run, &host, Left).unwrap();
    let monsters = w.monsters(run);
    assert_eq!((monsters.list[IT].health, monsters.stolen[0]), (0, 0));
}

#[test]
fn blackwood_has_a_pack_of_its_own_on_a_map_of_its_own() {
    let (w, host, run) = in_blackwood();
    let state = w.run(run);
    assert_eq!(state.dungeon, Dungeon::Blackwood);
    let map = Map::of(&state);
    assert_eq!(position(&w, run, &host), map.spawn(0));

    let monsters = w.monsters(run);
    let pack = &monsters.list[..map.slimes()];
    let count = |kind: Kind| pack.iter().filter(|m| m.kind == kind).count();
    // Twenty-two wait on a squad map: mostly Thornlings, and no slime.
    assert_eq!(
        [Kind::Wisp, Kind::Thornling, Kind::Werewolf, Kind::Slime].map(count),
        [3, 13, 6, 0]
    );
    assert!(pack.iter().all(|m| map.lairs().contains(&(m.x, m.y))));

    // The moon rises after the first quarter and has set before time is up.
    let ticks = (RoomSize::Squad.run_slots() / TICK_SLOTS) as u32;
    let rises = ticks / 4..ticks - MOON_TICKS;
    assert!(rises.contains(&monsters.moon_at), "{}", monsters.moon_at);
}

#[test]
fn the_alpha_charges_further_than_his_pack() {
    let (mut w, _, run) = facing(Kind::Alpha, 30, ALPHA_REACH);
    w.ticks(run, 1);
    assert_eq!(it(&w, run).aim, Some(Right));
    w.ticks(run, WEREWOLF_WINDUP_TICKS as u32);

    let alpha = it(&w, run);
    assert_eq!(w.monsters(run).damage[0], ALPHA_HIT);
    assert_eq!((alpha.x, alpha.y), (HERE.0 + ALPHA_REACH - 1, HERE.1));
}

#[test]
fn the_alpha_wakes_in_blackwood_once_the_gate_is_open() {
    let (mut w, _, run) = in_blackwood();
    let state = w.run(run);
    w.ticks(run, state.gate_tick() + 1);
    let at = w.monsters(run).master_at;
    assert!(at > state.gate_tick());
    assert_eq!(w.monsters(run).list[MASTER].health, 0);

    // He is up in the tick after the one the dice named.
    w.ticks(run, at - w.monsters(run).ticks + 1);
    let alpha = w.monsters(run).list[MASTER];
    assert_eq!(alpha.kind, Kind::Alpha);
    assert_eq!(alpha.health, RoomSize::Squad.master_health());
    // Where the map has his place, or a step from it: he may wander in the
    // tick he gets up in.
    let (x, y) = Map::of(&state).press();
    assert!(alpha.x.abs_diff(x) + alpha.y.abs_diff(y) <= 1);
}

#[test]
fn at_every_third_the_alpha_calls_dead_werewolves_to_him() {
    let health = RoomSize::Squad.master_health();
    let (mut w, host, run, toward) = before_the_alpha(health - health / 3 + 1);
    swing(&mut w, run, &host, toward).unwrap();

    let monsters = w.monsters(run);
    let alpha = monsters.list[MASTER];
    let called: Vec<_> = monsters.list[..MASTER]
        .iter()
        .filter(|m| m.health > 0)
        .collect();
    assert_eq!(called.len(), MASTER_BLANKS);
    for wolf in called {
        assert_eq!((wolf.kind, wolf.health), (Kind::Werewolf, WEREWOLF_HEALTH));
        assert_eq!(wolf.x.abs_diff(alpha.x) + wolf.y.abs_diff(alpha.y), 2);
    }
}

#[test]
fn the_blow_that_fells_the_alpha_leaves_his_fang() {
    let (mut w, host, run, toward) = before_the_alpha(1);
    // In half the runs the draw gives him his lash to leave.
    w.set_monsters(run, |monsters| monsters.leaves = Gear::Fang);
    swing(&mut w, run, &host, toward).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::Fang);
    assert_eq!(Gear::Fang.slot(), None);
}

#[test]
fn the_oracle_draws_the_map_and_puts_everyone_on_it() {
    let mut w = World::new();
    w.as_drawn = true;
    let mut drawn = HashSet::new();
    for _ in 0..12 {
        let host = Keypair::new();
        let run = w.play_as_drawn(RoomSize::Solo, &[host.insecure_clone()]);
        let state = w.run(run);
        let map = Map::of(&state);
        // Each is drawn with its gate in one of two places.
        drawn.insert(state.layout / 2);

        assert_eq!(position(&w, run, &host), map.spawn(0));
        let monsters = w.monsters(run);
        let pack = &monsters.list[..map.slimes()];
        assert!(pack.iter().all(|m| map.lairs().contains(&(m.x, m.y))));
        let chests = &monsters.chests[..map.chests()];
        let spots = map.chest_spots();
        assert!(chests.iter().all(|c| spots.contains(&(c.x, c.y))));
        w.wait_slots(7);
    }
    // A hero alone can be sent to a couple of dozen maps, and the dice get around.
    assert!(drawn.len() >= 4, "{drawn:?}");
}
