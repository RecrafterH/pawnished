mod common;

use {
    common::*,
    pawnished::{
        monsters::Kind, ATTACK_SLOTS, CALM_TICKS, MAX_TICKS_PER_CALL, SLIME_DROP_PERCENT,
        SLIME_HEALTH, SLIME_HIT, SLIME_REST_TICKS, SLIME_SIGHT, SLIME_WINDUP_TICKS, TICK_SLOTS,
    },
    Direction::{Down, Left, Right, Up},
};

/// Where the living slimes of a run are.
fn lairs_taken(w: &World, run: Pubkey) -> Vec<(u8, u8)> {
    let alive = w.monsters(run).list.into_iter().filter(|m| m.health > 0);
    // A bot stands where its seat's hero would have, in no lair.
    let pack = alive.filter(|m| m.kind != Kind::Bot);
    pack.map(|m| (m.x, m.y)).collect()
}

#[test]
fn the_oracle_picks_the_lairs_the_slimes_wake_in() {
    for (room, slimes, lairs) in [
        (RoomSize::Solo, 10, 16),
        (RoomSize::Duel, 10, 16),
        (RoomSize::Squad, 22, 36),
        (RoomSize::Full, 30, 48),
    ] {
        let mut w = World::new();
        let run = w.play_as_drawn(room, &[Keypair::new()]);
        let map = first_map(room);
        assert_eq!((map.slimes(), map.lairs().len()), (slimes, lairs));

        // The pack comes first in the list, at full health, each in a lair
        // of its own. Its last places are for the Pinchbats and the
        // Safebacks, one of each for every seven it has room for.
        let monsters = w.monsters(run);
        let (awake, unused) = monsters.list.split_at(slimes);
        let of = |kind| awake.iter().filter(|m| m.kind == kind).count();
        assert_eq!(
            (of(Kind::Pinchbat), of(Kind::Safeback)),
            (slimes / 7, slimes / 7)
        );
        assert!(awake[..slimes - 2 * (slimes / 7)]
            .iter()
            .all(|m| m.kind == Kind::Slime && m.health == SLIME_HEALTH));
        assert!(awake.iter().all(|m| m.health > 0));
        // Nothing else is awake but the bots of the seats nobody took.
        let bots = unused.iter().filter(|m| m.health > 0);
        assert!(bots.clone().all(|m| m.kind == Kind::Bot));
        assert_eq!(bots.count(), room.seats() - 1);
        let mut taken = lairs_taken(&w, run);
        assert!(taken.iter().all(|lair| map.lairs().contains(lair)));
        taken.sort();
        taken.dedup();
        assert_eq!(taken.len(), slimes);
    }
}

#[test]
fn a_monster_wakes_in_the_lair_nearest_to_each_hero() {
    let mut w = World::new();
    let pair = humans::<2>();
    let run = w.play_as_drawn(RoomSize::Duel, &pair);
    let map = Map::of(&w.run(run));
    let taken = lairs_taken(&w, run);
    // Two lairs may be as near as each other, and the two heroes may be
    // nearest to the same one: then the second gets the next one.
    let mut left = map.lairs().to_vec();
    for seat in 0..2 {
        let (x, y) = map.spawn(seat);
        let gap = |lair: &(u8, u8)| lair.0.abs_diff(x) as u16 + lair.1.abs_diff(y) as u16;
        let least = left.iter().map(gap).min().unwrap();
        let woken = left
            .iter()
            .position(|lair| gap(lair) == least && taken.contains(lair));
        left.swap_remove(woken.expect("a monster in one of the nearest lairs"));
    }
}

#[test]
fn no_two_runs_need_look_the_same() {
    let mut w = World::new();
    let first = w.play_as_drawn(RoomSize::Squad, &[Keypair::new()]);
    let second = w.play_as_drawn(RoomSize::Squad, &[Keypair::new()]);
    assert_ne!(lairs_taken(&w, first), lairs_taken(&w, second));

    // It is the oracle's answer that decides, and nothing else about a run.
    w.svm.set_vrf_randomness(Some([7; 32]));
    let third = w.play_as_drawn(RoomSize::Squad, &[Keypair::new()]);
    let fourth = w.play_as_drawn(RoomSize::Squad, &[Keypair::new()]);
    assert_eq!(lairs_taken(&w, third), lairs_taken(&w, fourth));
}

#[test]
fn nothing_stirs_in_the_first_seconds() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, (8, 3));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS - w.monsters(run).ticks);
    assert_eq!(slime(&w, run, NEAR), (5, 4));

    // Then it comes hopping, one tile every other tick.
    w.ticks(run, 1);
    assert_eq!(slime(&w, run, NEAR), (6, 4));
    for x in 7..=8 {
        w.ticks(run, 1);
        assert_eq!(slime(&w, run, NEAR), (x - 1, 4));
        w.ticks(run, 1);
        assert_eq!(slime(&w, run, NEAR), (x, 4));
    }
}

#[test]
fn a_slime_only_notices_a_hero_who_comes_close() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, (9, 3));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS + 2 - w.monsters(run).ticks);
    assert_eq!(SLIME_SIGHT, 4);
    assert_eq!(slime(&w, run, NEAR), (5, 4));

    step(&mut w, run, &host, Left);
    w.ticks(run, 1);
    assert_eq!(slime(&w, run, NEAR), (6, 4));
}

/// Two heroes on the duel map. A slime waits on (21, 21), out of sight of
/// both spawns; the guest stands two tiles to its left, the host comes down
/// to `host_at` above it.
/// Returns the damage each of them has taken once the slime has pounced.
fn two_near_a_slime(host_at: (u8, u8)) -> (u16, u16) {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    walk_to(&mut w, run, &guest, (19, 21));
    walk_to(&mut w, run, &host, host_at);
    // Until the first pounce lands.
    while w.monsters(run).damage == [0; 8] {
        w.ticks(run, 1);
    }
    let damage = w.monsters(run).damage;
    (damage[0], damage[1])
}

#[test]
fn a_slime_goes_for_the_nearest_hero() {
    let (host, guest) = two_near_a_slime((21, 17));
    assert!(host == 0 && guest > 0);
}

#[test]
fn the_lower_seat_is_picked_when_two_are_as_near() {
    let (host, guest) = two_near_a_slime((21, 19));
    assert!(host > 0 && guest == 0);
}

#[test]
fn a_slime_winds_up_and_pounces() {
    let (mut w, host, run) = slime_at_their_feet();

    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, Some(Up));
    w.ticks(run, SLIME_WINDUP_TICKS as u32 - 1);
    assert_eq!(w.monsters(run).damage[0], 0);
    w.ticks(run, 1);
    let monsters = w.monsters(run);
    assert_eq!(monsters.damage[0], SLIME_HIT);
    assert_eq!(monsters.list[NEAR].aim, None);
    assert_eq!(slime(&w, run, NEAR), (8, 4));

    // It rests before it winds up again. A hero who stands still all the
    // while is hit again and again, until they fall.
    let again = (SLIME_REST_TICKS + SLIME_WINDUP_TICKS) as u32;
    w.ticks(run, again - 1);
    assert_eq!(w.monsters(run).damage[0], SLIME_HIT);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).damage[0], 2 * SLIME_HIT);
    w.ticks(run, 4 * again);
    let monsters = w.monsters(run);
    assert_eq!(monsters.damage[0], HOST_HEALTH);
    assert!(monsters.is_dead(0));

    // The dead do nothing, and the slime loses interest.
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Left, number), "Dead");
    fails_with(w.attack(run, &host, Down, number), "Dead");
    for _ in 0..6 {
        w.ticks(run, 1);
        let monsters = w.monsters(run);
        assert_eq!(monsters.damage[0], HOST_HEALTH);
        assert_eq!(monsters.list[NEAR].aim, None);
        assert_eq!(slime(&w, run, NEAR), (8, 4));
    }
}

#[test]
fn a_slime_hops_closer_before_it_winds_up() {
    let (mut w, host, run) = alone();
    // Three tiles above the slime, in a straight line: one too far to pounce.
    walk_to(&mut w, run, &host, (5, 1));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS + 1 - w.monsters(run).ticks);
    assert_eq!(slime(&w, run, NEAR), (5, 3));
    assert_eq!(w.monsters(run).list[NEAR].aim, None);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, Some(Up));
}

#[test]
fn a_fallen_hero_is_in_nobodys_way() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.play(
        RoomSize::Squad,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    // The guest waits where the slime can't see them, even from the host's feet.
    walk_to(&mut w, run, &guest, (11, 1));
    walk_to(&mut w, run, &host, (8, 3));
    while !w.monsters(run).is_dead(0) {
        w.ticks(run, 1);
    }
    assert_eq!(slime(&w, run, NEAR), (8, 4));

    // Then they come to stand beyond the body, a tile too far to pounce at.
    // The slime hops onto the tile where the body lies and gets them from there.
    walk_to(&mut w, run, &guest, (8, 1));
    while w.monsters(run).damage[1] == 0 {
        w.ticks(run, 1);
    }
    assert_eq!(slime(&w, run, NEAR), (8, 2));
    assert_eq!(w.monsters(run).damage[1], SLIME_HIT);
}

#[test]
fn stepping_aside_makes_the_pounce_miss() {
    let (mut w, host, run) = slime_at_their_feet();
    w.ticks(run, 1);
    step(&mut w, run, &host, Left);

    // The slime leaps its two tiles past where the hero stood.
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    assert_eq!(slime(&w, run, NEAR), (8, 2));
    assert_eq!(w.monsters(run).damage[0], 0);
}

#[test]
fn a_slime_only_pounces_as_far_as_it_can_reach() {
    let (mut w, host, run) = slime_at_their_feet();
    w.ticks(run, 1);
    // Two tiles away is still in its way, three is not.
    walk_to(&mut w, run, &host, (8, 2));
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[0], SLIME_HIT);
    assert_eq!(slime(&w, run, NEAR), (8, 3));
}

/// A slime on (5, 41) with a desk below it, on (5, 42). The map has no
/// slime against a wall with floor beyond, so whoever waits there is made one.
fn walled(w: &mut World, run: Pubkey) -> usize {
    let list = w.monsters(run).list;
    let at = list
        .iter()
        .position(|waits| (waits.x, waits.y) == (5, 41))
        .unwrap();
    w.set_monsters(run, |monsters| {
        (monsters.list[at].kind, monsters.list[at].health) = (Kind::Slime, SLIME_HEALTH);
    });
    at
}

#[test]
fn a_wall_between_them_keeps_a_hero_safe() {
    let (mut w, host, run) = alone();
    // First to a tile it can't see, so that it is still on its spawn.
    let walled = walled(&mut w, run);
    walk_to(&mut w, run, &host, (7, 46));
    w.catch_up(run);
    assert_eq!(slime(&w, run, walled), (5, 41));

    // Two tiles away in a straight line, but beyond the desk: it can't
    // pounce through.
    walk_to(&mut w, run, &host, (5, 43));
    w.catch_up(run);
    let monsters = w.monsters(run);
    assert_eq!(monsters.list[walled].aim, None);
    assert_eq!(monsters.damage[0], 0);
}

#[test]
fn a_slime_is_in_the_way() {
    let (mut w, host, run) = slime_at_their_feet();
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Down, number), "Blocked");
}

#[test]
fn a_hit_throws_a_slime_back_and_breaks_its_wind_up() {
    let (mut w, host, run) = slime_at_their_feet();
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, Some(Up));

    swing(&mut w, run, &host, Down).unwrap();
    let hit = w.monsters(run).list[NEAR];
    assert_eq!((hit.x, hit.y), (8, 5));
    assert_eq!(hit.health, SLIME_HEALTH - 1);
    assert_eq!((hit.aim, hit.wait), (None, SLIME_WINDUP_TICKS));
    assert_eq!(w.player(run, &host).pouch(), 0);

    // A swing takes its time.
    let number = w.player(run, &host).last_action + 1;
    assert_eq!(
        w.player(run, &host).next_action_slot,
        w.slot() + ATTACK_SLOTS
    );
    fails_with(w.attack(run, &host, Down, number), "TooSoon");
    fails_with(w.attack(run, &host, Down, number - 1), "OldAction");

    // The slime needs a moment before it winds up again.
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, None);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, Some(Up));

    fails_with(swing(&mut w, run, &host, Left), "Missed");
}

#[test]
fn a_swing_lets_the_monsters_catch_up_first() {
    let (mut w, host, run) = slime_at_their_feet();
    let before = w.monsters(run).ticks;
    // Nobody ticks for three ticks: time for the slime to wind up and pounce.
    w.wait_slots(3 * TICK_SLOTS);
    swing(&mut w, run, &host, Down).unwrap();

    let monsters = w.monsters(run);
    assert_eq!(monsters.ticks, before + 3);
    assert_eq!(monsters.damage[0], SLIME_HIT);
    assert_eq!(monsters.list[NEAR].health, SLIME_HEALTH - 1);
    // It had just pounced, and the hit does not cut its rest short.
    assert_eq!(monsters.list[NEAR].wait, SLIME_REST_TICKS);
}

#[test]
fn nobody_swings_once_time_is_up() {
    let (mut w, host, run) = slime_at_their_feet();
    let end = w.read::<Run>(Ephemeral, &run).ends_at_slot;
    w.svm.warp_to_slot(end);
    fails_with(w.attack(run, &host, Down, 100), "NotRunning");
}

/// A wallet with a seat in two runs can't bring its hero from one into the
/// other, and nobody places their monsters in someone else's run.
#[test]
fn two_runs_never_mix() {
    let mut w = World::new();
    let (host, other) = (Keypair::new(), Keypair::new());
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    let another = w.create(&other, RoomSize::Duel, PURSE).unwrap();
    w.join(another, &host).unwrap();
    w.start(another, &other).unwrap();
    let players = [&other, &host].map(|p| player_address(&another, &p.pubkey()));
    for player in players {
        w.delegate(another, player).unwrap();
    }

    let stranger = Keypair::new();
    let mut ready = instruction(
        readying(another, monsters_address(&run), stranger.pubkey()),
        pawnished::instruction::ReadyRun {},
    );
    ready
        .accounts
        .extend(players.iter().map(|p| AccountMeta::new(*p, false)));
    fails_with(
        w.send_to(Ephemeral, ready, &[&stranger]),
        "ConstraintHasOne",
    );
    w.begin(another, &players).unwrap();

    let mut visit = instruction(
        pawnished::accounts::Attack {
            session: host.pubkey(),
            run: another,
            monsters: monsters_address(&another),
            player: player_address(&run, &host.pubkey()),
        },
        pawnished::instruction::Attack {
            direction: Left,
            number: 1,
        },
    );
    visit.accounts.extend(w.players_of(another));
    fails_with(w.send_to(Ephemeral, visit, &[&host]), "ConstraintHasOne");
}

#[test]
fn nobody_swings_for_another_player() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    let mut theft = instruction(
        pawnished::accounts::Attack {
            session: guest.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        pawnished::instruction::Attack {
            direction: Left,
            number: 1,
        },
    );
    theft.accounts.extend(w.players_of(run));
    fails_with(w.send_to(Ephemeral, theft, &[&guest]), "ConstraintHasOne");
}

#[test]
fn a_slime_against_a_wall_takes_the_hit_where_it_stands() {
    let (mut w, host, run) = alone();
    let walled = walled(&mut w, run);
    walk_to(&mut w, run, &host, (5, 40));
    swing(&mut w, run, &host, Down).unwrap();
    let hit = w.monsters(run).list[walled];
    assert_eq!((hit.x, hit.y, hit.health), (5, 41, SLIME_HEALTH - 1));
}

#[test]
fn a_dead_slime_leaves_dust_worth_a_share_of_the_purse() {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    assert_eq!(w.monsters(run).list[NEAR].health, 0);
    let pouch = w.player(run, &host);
    assert_eq!(pouch.pouch(), PURSE * SLIME_DROP_PERCENT / 100);
    // It is not HELLER until it is sold.
    assert_eq!(pouch.heller, 0);
    assert!(!w.monsters(run).is_dead(0));

    // A dead slime is in nobody's way.
    let dead = slime(&w, run, NEAR);
    walk_to(&mut w, run, &host, dead);
}

#[test]
fn a_late_tick_catches_up_a_few_ticks_at_a_time() {
    let (mut w, _, run) = alone();
    let late = 2 * MAX_TICKS_PER_CALL + 3;
    w.wait_slots(late as u64 * TICK_SLOTS + 3);
    w.tick(run).unwrap();
    assert_eq!(w.monsters(run).ticks, MAX_TICKS_PER_CALL);
    w.tick(run).unwrap();
    assert_eq!(w.monsters(run).ticks, 2 * MAX_TICKS_PER_CALL);
    w.tick(run).unwrap();
    w.tick(run).unwrap();
    assert_eq!(w.monsters(run).ticks, late);
}

#[test]
fn the_monsters_stop_when_the_run_ends() {
    let (mut w, _, run) = alone();
    let state: Run = w.read(Ephemeral, &run);
    let slots = state.room.run_slots() + state.room.overtime_slots();
    w.wait_slots(slots + 10 * TICK_SLOTS);
    let total = (slots / TICK_SLOTS) as u32;
    for _ in 0..total / MAX_TICKS_PER_CALL + 2 {
        w.tick(run).unwrap();
    }
    assert_eq!(w.monsters(run).ticks, total);
}

#[test]
fn a_tick_needs_every_player() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    w.start(run, &host).unwrap();
    let players = [&host, &guest].map(|p| player_address(&run, &p.pubkey()));
    for player in players {
        w.delegate(run, player).unwrap();
    }
    fails_with(w.tick(run), "NotRunning");
    w.begin(run, &players).unwrap();

    let monsters = monsters_address(&run);
    let tick = |players: &[Pubkey]| {
        let mut tick = instruction(
            pawnished::accounts::TickRun { run, monsters },
            pawnished::instruction::TickRun {},
        );
        tick.accounts
            .extend(players.iter().map(|p| AccountMeta::new_readonly(*p, false)));
        tick
    };
    for wrong in [
        &players[..1],
        &[players[1], players[0]],
        &[players[0], players[0]],
    ] {
        fails_with(
            w.send_to(Ephemeral, tick(wrong), &[&Keypair::new()]),
            "WrongPlayers",
        );
    }
    w.send_to(Ephemeral, tick(&players), &[&Keypair::new()])
        .unwrap();
}

#[test]
fn the_monsters_of_another_run_do_not_count() {
    let (mut w, host, run) = alone();
    let other = Keypair::new();
    let another = w.play(RoomSize::Solo, &[other.insecure_clone()]);
    let monsters = monsters_address(&another);
    let player = player_address(&run, &host.pubkey());
    let wallet = host.pubkey();

    let step = instruction(
        pawnished::accounts::MovePlayer {
            session: wallet,
            run,
            monsters,
            player,
        },
        pawnished::instruction::MovePlayer {
            direction: Left,
            number: 1,
        },
    );
    let mut attack = instruction(
        pawnished::accounts::Attack {
            session: wallet,
            run,
            monsters,
            player,
        },
        pawnished::instruction::Attack {
            direction: Left,
            number: 1,
        },
    );
    let mut tick = instruction(
        pawnished::accounts::TickRun { run, monsters },
        pawnished::instruction::TickRun {},
    );
    attack.accounts.extend(w.players_of(run));
    tick.accounts.extend(w.players_of(run));
    for swapped in [step, attack, tick] {
        fails_with(w.send_to(Ephemeral, swapped, &[&host]), "ConstraintHasOne");
    }
}

/// Without a compute budget instruction a transaction gets 200,000 units.
/// The largest catch-up in the fullest room has to fit with room to spare.
#[test]
fn a_tick_in_a_full_room_fits_the_budget() {
    let mut w = World::new();
    let everyone: Vec<_> = (0..8).map(|_| Keypair::new()).collect();
    let run = w.play(RoomSize::Full, &everyone);
    w.wait_slots(3 * MAX_TICKS_PER_CALL as u64 * TICK_SLOTS);
    for _ in 0..3 {
        w.tick(run).unwrap();
    }
    assert_eq!(w.monsters(run).ticks, 3 * MAX_TICKS_PER_CALL);
    assert!(w.last_cost < 120_000, "{} units", w.last_cost);
}

/// In the full map two slimes wait close together, on (7, 7) and (6, 8).
/// A hero beside them draws both and steps out of their pounces, so the
/// slimes leap at each other. The checks in `ticks` do the rest.
#[test]
fn slimes_never_land_on_each_other() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Full, &[host.insecure_clone()]);
    let map = first_map(RoomSize::Full);
    walk_to(&mut w, run, &host, (7, 5));
    w.catch_up(run);

    let mut stopped_by_a_slime = 0;
    for _ in 0..80 {
        let before = w.monsters(run);
        let (x, y) = position(&w, run, &host);
        // A pounce that lands on the next tick and has the hero in its way.
        let coming = before.list.iter().any(|m| {
            let Some(aim) = m.aim.filter(|_| m.health > 0 && m.wait == 1) else {
                return false;
            };
            let first = aim.from(m.x, m.y);
            first == (x, y)
                || (!map.is_wall(first.0, first.1) && aim.from(first.0, first.1) == (x, y))
        });
        if coming {
            let number = ready(&mut w, run, &host);
            let aside = [Left, Right, Up, Down]
                .into_iter()
                .find(|d| w.step(run, &host, *d, number).is_ok());
            assert!(aside.is_some());
        }
        w.ticks(run, 1);

        let after = w.monsters(run);
        for (was, now) in before.list.iter().zip(&after.list) {
            let Some(aim) = was.aim.filter(|_| now.aim.is_none() && was.health > 0) else {
                continue;
            };
            let next = aim.from(now.x, now.y);
            let leapt = was.x.abs_diff(now.x) + was.y.abs_diff(now.y);
            if leapt < 2 && after.at(next.0, next.1).is_some() {
                stopped_by_a_slime += 1;
            }
        }
    }
    assert!(stopped_by_a_slime > 0);
}
