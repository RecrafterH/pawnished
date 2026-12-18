mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster},
        LOAN_PURSES, PINCHBAT_HEALTH, PINCHBAT_REST_TICKS, PINCH_PERCENT, SAFEBACK_HEALTH,
        SAFEBACK_HIT, SAFEBACK_REST_TICKS, SAFEBACK_WINDUP_TICKS, SLIME_WINDUP_TICKS,
    },
    Direction::{Down, Left, Right, Up},
};

/// A hero on (8, 3) of the squad map and, in place of the slime that waits
/// below them on (8, 4), a monster of another kind.
fn beside(kind: Kind, health: u8) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = slime_at_their_feet();
    put(&mut w, run, kind, health, |_| ());
    (w, host, run)
}

fn put(w: &mut World, run: Pubkey, kind: Kind, health: u8, change: impl FnOnce(&mut Monster)) {
    w.set_monsters(run, |monsters| {
        let mut monster = Monster {
            kind,
            x: 8,
            y: 4,
            health,
            ..Default::default()
        };
        change(&mut monster);
        monsters.list[NEAR] = monster;
    });
}

fn carried(w: &World, run: Pubkey, who: &Keypair) -> u64 {
    w.run(run).carried(&w.player(run, who), &w.monsters(run))
}

/// Ticks until the Pinchbat below the hero has swooped.
fn robbed(w: &mut World, run: Pubkey) {
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, Some(Up));
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).list[NEAR].aim, None);
}

#[test]
fn a_pinchbat_takes_a_share_of_the_coins_and_no_health() {
    let (mut w, host, run) = beside(Kind::Pinchbat, PINCHBAT_HEALTH);
    let before = carried(&w, run, &host);
    assert_eq!(before, PURSE);
    robbed(&mut w, run);

    let monsters = w.monsters(run);
    let loot = PURSE * PINCH_PERCENT / 100;
    assert_eq!(monsters.stolen[0], loot);
    assert_eq!(monsters.list[NEAR].robbed, Some(0));
    assert_eq!(monsters.damage[0], 0);
    assert_eq!(carried(&w, run, &host), before - loot);
}

#[test]
fn stepping_aside_leaves_it_with_empty_claws() {
    let (mut w, host, run) = beside(Kind::Pinchbat, PINCHBAT_HEALTH);
    w.ticks(run, 1);
    step(&mut w, run, &host, Right);
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    let monsters = w.monsters(run);
    assert_eq!((monsters.stolen[0], monsters.list[NEAR].robbed), (0, None));

    // It comes after them, but takes two seconds before it swoops again.
    for _ in 1..PINCHBAT_REST_TICKS {
        w.ticks(run, 1);
        assert_eq!(w.monsters(run).list[NEAR].aim, None);
    }
    assert_eq!(slime(&w, run, NEAR), (9, 4));
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, Some(Up));
}

#[test]
fn it_flies_off_with_the_coins_slower_than_a_hero_runs() {
    let (mut w, host, run) = beside(Kind::Pinchbat, PINCHBAT_HEALTH);
    robbed(&mut w, run);
    let hero = position(&w, run, &host);
    let gap = |w: &World| {
        let (x, y) = slime(w, run, NEAR);
        x.abs_diff(hero.0) + y.abs_diff(hero.1)
    };
    // A tile every other tick, and never back toward the hero.
    for far in (gap(&w)..).skip(1).take(4) {
        w.ticks(run, 2);
        assert_eq!(gap(&w), far);
    }
    assert_eq!(w.monsters(run).list[NEAR].aim, None);
}

#[test]
fn killing_it_gives_the_coins_back() {
    let (mut w, host, run) = beside(Kind::Pinchbat, 1);
    robbed(&mut w, run);
    let short = carried(&w, run, &host);
    assert!(short < PURSE);

    // It is laden and has only fled a tile or two.
    hunt(&mut w, run, &host, NEAR);
    let monsters = w.monsters(run);
    assert_eq!(monsters.list[NEAR].health, 0);
    assert_eq!((monsters.stolen[0], monsters.list[NEAR].robbed), (0, None));
    assert_eq!(carried(&w, run, &host), PURSE);
}

#[test]
fn only_one_bat_ever_holds_a_heros_coins() {
    let (mut w, host, run) = beside(Kind::Pinchbat, PINCHBAT_HEALTH);
    robbed(&mut w, run);
    let loot = w.monsters(run).stolen[0];

    // A second one right beside them has no eyes for them.
    let (x, y) = position(&w, run, &host);
    w.set_monsters(run, |monsters| {
        monsters.list[0] = Monster {
            kind: Kind::Pinchbat,
            x: x + 1,
            y,
            health: PINCHBAT_HEALTH,
            ..Default::default()
        };
    });
    w.ticks(run, 2 * PINCHBAT_REST_TICKS as u32);
    let monsters = w.monsters(run);
    assert_eq!(monsters.stolen[0], loot);
    assert_eq!(
        (monsters.list[0].aim, monsters.list[0].robbed),
        (None, None)
    );
    assert_eq!(slime(&w, run, 0), (x + 1, y));
}

#[test]
fn the_coins_of_a_hero_who_is_gone_stay_lost() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    w.ticks(run, 1);
    // A bat that holds the guest's coins hangs below the host.
    let loot = PURSE * PINCH_PERCENT / 100;
    let (x, y) = position(&w, run, &host);
    assert!(!first_map(RoomSize::Duel).is_wall(x, y + 1));
    w.set_monsters(run, |monsters| {
        monsters.stolen[1] = loot;
        monsters.list[0] = Monster {
            kind: Kind::Pinchbat,
            x,
            y: y + 1,
            health: 1,
            robbed: Some(1),
            wait: u8::MAX,
            ..Default::default()
        };
    });
    w.spirit_away(run, &guest);
    swing(&mut w, run, &host, Down).unwrap();

    let monsters = w.monsters(run);
    assert_eq!(monsters.list[0].health, 0);
    assert_eq!(monsters.stolen[1], loot);
    assert_eq!(carried(&w, run, &guest), PURSE - loot);
    assert_eq!(carried(&w, run, &host), PURSE);
}

#[test]
fn what_a_bat_holds_counts_against_the_red_line() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, first_map(RoomSize::Squad).stalls()[0]);
    w.borrow(run, &host, LOAN_PURSES * PURSE).unwrap();
    w.catch_up(run);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).usurer.prey, None);

    // With a fifth of what they carry gone, the debt is over the line.
    let fifth = carried(&w, run, &host) / 5;
    w.set_monsters(run, |monsters| monsters.stolen[0] = fifth);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).usurer.prey, Some(0));
}

#[test]
fn a_safeback_takes_no_blow_from_the_front() {
    let (mut w, host, run) = beside(Kind::Safeback, SAFEBACK_HEALTH);
    // It has turned to the hero above it.
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].facing, Up);
    for _ in 0..3 {
        swing(&mut w, run, &host, Down).unwrap();
    }
    let safeback = w.monsters(run).list[NEAR];
    assert_eq!(safeback.health, SAFEBACK_HEALTH);
    assert_eq!((safeback.x, safeback.y), (8, 4));
}

#[test]
fn from_the_side_or_behind_it_can_be_hurt_but_not_moved() {
    for facing in [Left, Right, Down] {
        let (mut w, host, run) = beside(Kind::Safeback, SAFEBACK_HEALTH);
        // Resting, so it does not turn.
        put(&mut w, run, Kind::Safeback, SAFEBACK_HEALTH, |safeback| {
            safeback.facing = facing;
            safeback.wait = u8::MAX;
        });
        swing(&mut w, run, &host, Down).unwrap();
        let safeback = w.monsters(run).list[NEAR];
        assert_eq!(safeback.health, SAFEBACK_HEALTH - 1);
        assert_eq!((safeback.x, safeback.y), (8, 4));
    }
}

#[test]
fn its_slam_hits_everyone_around_it() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    // The host straight above it, the guest at a corner of it.
    let (x, y) = position(&w, run, &host);
    let map = first_map(RoomSize::Duel);
    assert!(!map.is_wall(x, y + 1) && !map.is_wall(x + 1, y + 2));
    w.place(run, &guest, (x + 1, y + 2));
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            monster.health = 0;
            monster.wait = u8::MAX;
        }
        monsters.list[0] = Monster {
            kind: Kind::Safeback,
            x,
            y: y + 1,
            health: SAFEBACK_HEALTH,
            ..Default::default()
        };
    });
    w.catch_up(run);
    w.ticks(
        run,
        pawnished::CALM_TICKS.saturating_sub(w.monsters(run).ticks) + 1,
    );
    assert!(w.monsters(run).list[0].aim.is_some());

    w.ticks(run, SAFEBACK_WINDUP_TICKS as u32 - 1);
    assert_eq!(w.monsters(run).damage[..2], [0, 0]);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).damage[..2], [SAFEBACK_HIT, SAFEBACK_HIT]);
}

#[test]
fn a_blow_does_not_stop_its_slam() {
    let (mut w, host, run) = beside(Kind::Safeback, SAFEBACK_HEALTH);
    w.ticks(run, 1);
    // Winding up, it does not turn: a hero behind it gets a blow in.
    w.place(run, &host, (8, 5));
    swing(&mut w, run, &host, Up).unwrap();
    let safeback = w.monsters(run).list[NEAR];
    assert_eq!(safeback.health, SAFEBACK_HEALTH - 1);
    assert_eq!(safeback.aim, Some(Up));

    w.ticks(run, SAFEBACK_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[0], SAFEBACK_HIT);
}

#[test]
fn it_does_not_turn_while_it_rests_after_a_slam() {
    let (mut w, host, run) = beside(Kind::Safeback, SAFEBACK_HEALTH);
    w.ticks(run, 1 + SAFEBACK_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[0], SAFEBACK_HIT);

    // Round it while it sits: right, down twice, left, and it is above them.
    for direction in [Right, Down, Down, Left] {
        step(&mut w, run, &host, direction);
    }
    assert_eq!(position(&w, run, &host), (8, 5));
    w.catch_up(run);
    let safeback = w.monsters(run).list[NEAR];
    assert_eq!((safeback.facing, safeback.aim), (Up, None));
    assert!(safeback.wait > 0 && safeback.wait < SAFEBACK_REST_TICKS);

    swing(&mut w, run, &host, Up).unwrap();
    assert_eq!(w.monsters(run).list[NEAR].health, SAFEBACK_HEALTH - 1);
}
