mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, HOUNDS, MASTER},
        HOUNDS_A_HERO, HOUND_HEALTH, HOUND_HIT, HOUND_PACK, HOUND_REACH, HOUND_WAVES,
        IMP_AFTER_GATE_TICKS, LATE_TOLL_PERCENT, MAX_HOUNDS, MAX_TICKS_PER_CALL, SOLO_TOLL_PERCENT,
        TICK_SLOTS, TOLL_END_PERCENT, WAKE_DISTANCE,
    },
    Direction::Left,
};

/// One hero alone on the squad map, too tough to fall, a tick before time
/// is up. Nothing else is awake down there.
fn before_time_is_up() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    let up = w.run(run).time_up_tick();
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            (monster.health, monster.wait) = (0, u8::MAX);
        }
        monsters.health[0] = u16::MAX;
        monsters.ticks = up - 1;
    });
    w.ticks(run, 1);
    (w, host, run)
}

fn hounds(w: &World, run: Pubkey) -> Vec<Monster> {
    let pack = w.monsters(run).list[HOUNDS..].to_vec();
    pack.into_iter().filter(|hound| hound.health > 0).collect()
}

/// A wave of the overtime, in ticks.
fn wave(w: &World, run: Pubkey) -> u32 {
    (w.run(run).room.overtime_slots() / TICK_SLOTS) as u32 / HOUND_WAVES as u32
}

/// Sets one hound of the first wave a tile to the hero's left, asleep on
/// its feet, and nothing else.
fn hound_at_their_side(waves: u8) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = before_time_is_up();
    let (x, y) = position(&w, run, &host);
    w.set_monsters(run, |monsters| {
        monsters.hounds = waves;
        monsters.list[HOUNDS] = Monster {
            kind: Kind::Hound,
            x: x - 1,
            y,
            health: HOUND_HEALTH,
            wait: u8::MAX,
            ..Default::default()
        };
    });
    (w, host, run)
}

#[test]
fn the_run_goes_on_when_time_is_up_and_the_hounds_are_loosed() {
    let (mut w, host, run) = before_time_is_up();
    assert_eq!(w.monsters(run).hounds, 0);
    assert!(hounds(&w, run).is_empty());

    w.ticks(run, 1);
    let state = w.run(run);
    assert!(state.in_play(w.slot()));
    assert_eq!(w.monsters(run).hounds, 1);
    let pack = hounds(&w, run);
    assert_eq!(pack.len(), HOUND_PACK + HOUNDS_A_HERO);
    // Each came out of a lair the hero could not see.
    let (x, y) = position(&w, run, &host);
    let map = Map::of(&state);
    for hound in pack {
        assert_eq!((hound.kind, hound.health), (Kind::Hound, HOUND_HEALTH));
        // It may have taken its first step by now.
        let near = |&(lx, ly): &(u8, u8)| hound.x.abs_diff(lx) + hound.y.abs_diff(ly) <= 1;
        assert!(map.lairs().iter().any(near));
        assert!(hound.x.abs_diff(x) + hound.y.abs_diff(y) + 1 >= WAKE_DISTANCE);
    }
}

#[test]
fn three_waves_come_and_each_brings_the_fallen_back() {
    let (mut w, _, run) = before_time_is_up();
    w.ticks(run, 1);
    let pack = hounds(&w, run).len();
    let wave = wave(&w, run);

    for loosed in 2..=HOUND_WAVES {
        w.set_monsters(run, |monsters| monsters.list[HOUNDS].health = 0);
        w.ticks(run, wave - 1);
        assert_eq!(w.monsters(run).hounds, loosed - 1);
        assert_eq!(hounds(&w, run).len(), pack - 1);

        w.ticks(run, 1);
        assert_eq!(w.monsters(run).hounds, loosed);
        assert_eq!(hounds(&w, run).len(), pack);
    }
    // After the last wave a dead hound stays dead. None would be.
    w.set_monsters(run, |monsters| monsters.list[HOUNDS].health = 0);
    w.ticks(run, wave - 1);
    assert_eq!(w.monsters(run).hounds, HOUND_WAVES);
    assert_eq!(hounds(&w, run).len(), pack - 1);
}

#[test]
fn a_full_room_gets_as_many_hounds_as_there_are_places() {
    let mut w = World::new();
    let everyone: Vec<_> = (0..8).map(|_| Keypair::new()).collect();
    let run = w.play(RoomSize::Full, &everyone);
    let up = w.run(run).time_up_tick();
    w.set_monsters(run, |monsters| {
        monsters.health = [u16::MAX; 8];
        monsters.ticks = up;
    });
    w.ticks(run, 1);
    assert_eq!(hounds(&w, run).len(), MAX_HOUNDS as usize);
}

#[test]
fn no_hound_comes_for_an_empty_dungeon() {
    let (mut w, host, run) = before_time_is_up();
    w.spirit_away(run, &host);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).hounds, 1);
    assert!(hounds(&w, run).is_empty());
}

#[test]
fn a_hound_of_the_first_waves_dies_and_leaves_nothing() {
    let (mut w, host, run) = hound_at_their_side(1);
    let left = w.monsters(run).loot_left;
    for _ in 0..HOUND_HEALTH {
        // A blow throws it back a tile, and the hero steps after it.
        let hound = w.monsters(run).list[HOUNDS];
        walk_to(&mut w, run, &host, (hound.x + 1, hound.y));
        swing(&mut w, run, &host, Left).unwrap();
    }
    assert!(hounds(&w, run).is_empty());
    let player = w.player(run, &host);
    assert_eq!((player.pouch(), player.fragments), (0, [0; 3]));
    assert_eq!(w.monsters(run).loot_left, left);
}

#[test]
fn no_blow_hurts_a_hound_of_the_last_wave_but_it_is_thrown_back() {
    let (mut w, host, run) = hound_at_their_side(HOUND_WAVES);
    let (x, y) = position(&w, run, &host);
    swing(&mut w, run, &host, Left).unwrap();
    let hound = w.monsters(run).list[HOUNDS];
    assert_eq!(hound.health, HOUND_HEALTH);
    assert_eq!((hound.x, hound.y), (x - 2, y));
}

#[test]
fn a_hound_bites_hard() {
    let (mut w, host, run) = hound_at_their_side(1);
    w.set_monsters(run, |monsters| {
        monsters.list[HOUNDS].wait = 0;
        monsters.health[0] = Hero::Garrick.health();
    });
    for _ in 0..8 {
        w.ticks(run, 1);
        if w.monsters(run).damage[0] > 0 {
            break;
        }
    }
    assert_eq!(w.monsters(run).damage[0], HOUND_HIT);
    assert!(!w.monsters(run).is_dead(0));
    // Still inside and still alive: the gate is open to them.
    walk_to(&mut w, run, &host, gate(RoomSize::Squad));
}

#[test]
fn a_hound_that_loses_its_prey_behind_a_wall_comes_out_of_another_lair() {
    let (mut w, host, run) = before_time_is_up();
    let map = first_map(RoomSize::Squad);
    let (x, y) = position(&w, run, &host);
    // The nearest floor in the hero's row with a wall right in its way that
    // a step to the side does not get it past.
    let behind = |to: u8| {
        let next = if to < x { to + 1 } else { to - 1 };
        to.abs_diff(x) > 1
            && !map.is_wall(to, y)
            && (y - 1..=y + 1).all(|row| map.is_wall(next, row))
    };
    let from = (1..u8::MAX)
        .filter(|&to| behind(to))
        .min_by_key(|to| to.abs_diff(x));
    let from = from.expect("a wall across the hero's row");
    w.set_monsters(run, |monsters| {
        // Whatever bit them on the way here does not count.
        monsters.damage[0] = 0;
        monsters.hounds = 1;
        // The rest of the first wave is not in this.
        for hound in &mut monsters.list[HOUNDS..] {
            hound.health = 0;
        }
        monsters.list[HOUNDS] = Monster {
            kind: Kind::Hound,
            x: from,
            y,
            health: HOUND_HEALTH,
            ..Default::default()
        };
    });

    // It runs to and fro in its corner a while. Then it is sent again, and bites.
    let before_the_next = wave(&w, run) - 2;
    w.ticks(run, before_the_next);
    assert!(w.monsters(run).damage[0] > 0);
}

#[test]
fn the_later_waves_run_faster() {
    /// How often the quickest hound moved in the four ticks after a wave.
    fn steps(waves: u8) -> usize {
        let (mut w, _, run) = before_time_is_up();
        w.ticks(run, 1);
        w.set_monsters(run, |monsters| monsters.hounds = waves);
        let mut moved = [0; MAX_HOUNDS as usize];
        for _ in 0..4 {
            let before = w.monsters(run).list;
            w.ticks(run, 1);
            let after = w.monsters(run).list;
            for hound in 0..MAX_HOUNDS as usize {
                let (was, is) = (before[HOUNDS + hound], after[HOUNDS + hound]);
                moved[hound] += ((was.x, was.y) != (is.x, is.y)) as usize;
            }
        }
        moved.into_iter().max().unwrap()
    }
    assert_eq!(steps(1), 2);
    assert!(steps(2) > 2);
}

#[test]
fn the_toll_climbs_to_the_late_fee_while_the_hounds_are_out() {
    let (w, _, run) = alone();
    let state = w.run(run);
    let (up, ends) = (state.time_up_slot(), state.ends_at_slot);
    let (floor, late) = (
        PURSE * TOLL_END_PERCENT / 100,
        PURSE * LATE_TOLL_PERCENT / 100,
    );
    assert_eq!(state.toll(up), floor);
    assert_eq!(state.toll((up + ends) / 2), (floor + late) / 2);
    assert_eq!(state.toll(ends), late);

    // A hero alone pays their share of it, as of any toll.
    let mut w = World::new();
    let run = w.play(RoomSize::Solo, &[Keypair::new()]);
    let state = w.run(run);
    assert_eq!(
        state.toll(state.ends_at_slot),
        late * SOLO_TOLL_PERCENT / 100
    );
}

#[test]
fn whoever_reaches_the_gate_in_overtime_pays_the_late_fee_and_is_out() {
    let (mut w, host, run) = before_time_is_up();
    walk_to(&mut w, run, &host, gate(RoomSize::Squad));
    w.ticks(run, wave(&w, run));
    // With winnings enough to pay the whole of it.
    w.set_player(run, &host, |player| player.heller = PURSE);
    let toll = w.toll_due(run, &host);
    assert_eq!(toll, w.run(run).toll(w.slot()));
    assert!(toll > PURSE * TOLL_END_PERCENT / 100);

    w.leave_run(run, &host, 0).unwrap();
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    // The Usurer takes his cut of what is left of the winnings.
    let cut = (PURSE - toll) * pawnished::CUT_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET + PURSE - toll - cut);
}

/// The heaviest call of the overtime: a full room with the surge up, the
/// Mintmaster awake and every hound on its way, played three ticks late.
#[test]
fn a_late_tick_with_the_hounds_out_fits_the_budget() {
    let mut w = World::new();
    let everyone: Vec<_> = (0..8).map(|_| Keypair::new()).collect();
    let run = w.play(RoomSize::Full, &everyone);
    for who in &everyone {
        w.set_player(run, who, |player| player.borrowed = PURSE);
    }
    let gate = w.run(run).gate_tick();
    w.set_monsters(run, |monsters| {
        monsters.health = [u16::MAX; 8];
        monsters.master_at = 1;
    });
    w.ticks(run, gate + IMP_AFTER_GATE_TICKS + 1);
    let up = w.run(run).time_up_tick();
    w.set_monsters(run, |monsters| monsters.ticks = up);
    w.ticks(run, 2);
    assert_eq!(hounds(&w, run).len(), MAX_HOUNDS as usize);
    assert!(w.monsters(run).list[..=MASTER].iter().all(|m| m.health > 0));

    w.wait_slots(MAX_TICKS_PER_CALL as u64 * TICK_SLOTS);
    w.tick(run).unwrap();
    assert!(w.last_cost < 170_000, "{} units", w.last_cost);
}

#[test]
fn a_hound_close_by_behind_a_wall_is_sent_off_in_the_end() {
    let (mut w, host, run) = before_time_is_up();
    let map = first_map(RoomSize::Squad);
    // A hero's tile, and floor within a charge along its row, behind a wall
    // that a step to the side does not get past.
    let walled = |(x, y): (u8, u8), to: u8| {
        let next = if to < x { to + 1 } else { to - 1 };
        !map.is_wall(x, y)
            && !map.is_wall(to, y)
            && (y - 1..=y + 1).all(|row| map.is_wall(next, row))
    };
    let ((x, y), from) = (1..u8::MAX)
        .flat_map(|y| (HOUND_REACH..u8::MAX - HOUND_REACH).map(move |x| (x, y)))
        .find_map(|at| {
            let near = (2..=HOUND_REACH).flat_map(|gap| [at.0 - gap, at.0 + gap]);
            near.into_iter()
                .find(|&to| walled(at, to))
                .map(|to| (at, to))
        })
        .expect("a wall within a charge of some floor");
    w.place(run, &host, (x, y));
    w.set_monsters(run, |monsters| {
        monsters.hounds = 1;
        for hound in &mut monsters.list[HOUNDS..] {
            hound.health = 0;
        }
        monsters.list[HOUNDS] = Monster {
            kind: Kind::Hound,
            x: from,
            y,
            health: HOUND_HEALTH,
            ..Default::default()
        };
    });

    // It may pace there a while, but in the end it comes out of a lair.
    let mut was = (from, y);
    for _ in 0..200 {
        w.ticks(run, 1);
        let hound = w.monsters(run).list[HOUNDS];
        if hound.x.abs_diff(was.0) + hound.y.abs_diff(was.1) > 1 {
            return;
        }
        was = (hound.x, hound.y);
    }
    panic!("the hound still waits behind the wall");
}
