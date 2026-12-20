mod common;

use {
    common::*,
    pawnished::{accounts, instruction as ix, EARLY_SLOTS, SLOTS_PER_SECOND, STEP_SLOTS},
    Direction::{Down, Left, Right, Up},
};

#[test]
fn a_run_begins_with_everyone_on_their_spawn() {
    for (room, seconds) in [
        (RoomSize::Solo, 180),
        (RoomSize::Duel, 180),
        (RoomSize::Squad, 300),
        (RoomSize::Full, 300),
    ] {
        let mut w = World::new();
        let everyone: Vec<_> = (0..room.seats()).map(|_| Keypair::new()).collect();
        let address = w.play(room, &everyone);

        let run: Run = w.read(Ephemeral, &address);
        assert_eq!(run.phase, Phase::Running);
        assert_eq!(run.time_up_slot(), w.slot() + seconds * SLOTS_PER_SECOND);
        assert_eq!(run.ends_at_slot, run.time_up_slot() + room.overtime_slots());
        let map = first_map(room);
        for (seat, who) in everyone.iter().enumerate() {
            let at = position(&w, address, who);
            assert_eq!(at, map.spawn(seat));
            assert!(!map.is_wall(at.0, at.1));
        }
    }
}

#[test]
fn the_clock_waits_until_everyone_is_on_the_rollup() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    let players = [&host, &guest].map(|p| player_address(&run, &p.pubkey()));

    fails_with(w.delegate(run, players[0]), "NotStarting");
    w.start(run, &host).unwrap();
    w.delegate(run, players[0]).unwrap();
    fails_with(w.begin(run, &players), "InvalidWritableAccount");
    fails_with(w.begin(run, &players[..1]), "WrongPlayers");

    w.delegate(run, players[1]).unwrap();
    fails_with(w.begin(run, &[players[1], players[0]]), "WrongPlayers");
    fails_with(w.begin(run, &[players[0], players[0]]), "WrongPlayers");
    fails_with(w.step(run, &host, Right, 1), "NotRunning");
    w.begin(run, &players).unwrap();
    fails_with(w.begin(run, &players), "NotStarting");
}

#[test]
fn only_the_oracle_begins_a_run() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Solo, PURSE).unwrap();
    w.start(run, &host).unwrap();
    let player = player_address(&run, &host.pubkey());
    w.delegate(run, player).unwrap();

    // Whoever could send the answer themselves could pick the lairs and the prices.
    let forger = Keypair::new();
    let begin = instruction(
        accounts::BeginRun {
            vrf_program_identity: forger.pubkey(),
            run,
            monsters: monsters_address(&run),
        },
        ix::BeginRun {
            randomness: [0; 32],
        },
    );
    fails_with(w.send_to(Ephemeral, begin, &[&forger]), "ConstraintAddress");
    assert_eq!(w.read::<Run>(Ephemeral, &run).phase, Phase::Starting);

    w.begin(run, &[player]).unwrap();
    assert_eq!(w.read::<Run>(Ephemeral, &run).phase, Phase::Running);
}

#[test]
fn the_first_answer_begins_the_run_and_the_others_change_nothing() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Solo, PURSE).unwrap();
    w.start(run, &host).unwrap();
    let player = player_address(&run, &host.pubkey());
    w.delegate(run, player).unwrap();

    // Two pages ask in the same moment.
    w.ready_run(run, &[player]).unwrap();
    w.ready_run(run, &[player]).unwrap();
    w.svm.set_vrf_randomness(Some([1; 32]));
    let first = w.svm.warp_to_slot(w.slot() + 1);
    assert_eq!(first.len(), 2);
    let began: Run = w.read(Ephemeral, &run);
    let woke = w.monsters(run);
    assert_eq!(began.time_up_slot(), w.slot() + began.room.run_slots());

    // And one more, late, with another answer.
    w.svm.set_vrf_randomness(Some([2; 32]));
    w.wait_slots(50);
    fails_with(w.ready_run(run, &[player]), "NotStarting");
    assert!(first.iter().all(|answer| answer.is_ok()));
    assert_eq!(
        w.read::<Run>(Ephemeral, &run).ends_at_slot,
        began.ends_at_slot
    );
    assert_eq!(
        w.monsters(run).list.map(|m| (m.x, m.y)),
        woke.list.map(|m| (m.x, m.y))
    );
}

#[test]
fn a_seat_in_another_run_does_not_count() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    let other = w.create(&guest, RoomSize::Solo, PURSE).unwrap();
    w.start(run, &host).unwrap();
    w.start(other, &guest).unwrap();

    let host_here = player_address(&run, &host.pubkey());
    let guest_there = player_address(&other, &guest.pubkey());
    w.delegate(run, host_here).unwrap();
    w.delegate(other, guest_there).unwrap();
    fails_with(w.begin(run, &[host_here, guest_there]), "WrongPlayers");
}

#[test]
fn a_player_only_goes_to_the_rollup_with_their_own_run() {
    let mut w = World::new();
    let [host, other] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    let started = w.create(&other, RoomSize::Duel, PURSE).unwrap();
    w.start(started, &other).unwrap();

    let player = player_address(&run, &host.pubkey());
    fails_with(w.delegate(started, player), "WrongPlayers");
}

#[test]
fn players_walk_one_tile_at_a_time_and_stop_at_walls() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    let guest_at = position(&w, run, &guest);
    let map = first_map(RoomSize::Duel);

    let mut number = 0;
    for (direction, dx, dy) in [(Up, 0, -1), (Right, 1, 0), (Down, 0, 1), (Left, -1, 0)] {
        loop {
            let (x, y) = position(&w, run, &host);
            let next = ((x as i8 + dx) as u8, (y as i8 + dy) as u8);
            number += 1;
            w.wait_slots(STEP_SLOTS);
            let result = w.step(run, &host, direction, number);
            if map.is_wall(next.0, next.1) {
                fails_with(result, "Blocked");
                assert_eq!(position(&w, run, &host), (x, y));
                break;
            }
            result.unwrap();
            assert_eq!(position(&w, run, &host), next);
        }
    }
    assert_eq!(position(&w, run, &guest), guest_at);
}

/// Back and forth between two floor tiles, for tests that only need steps.
fn pace(number: u32) -> Direction {
    if number % 2 == 1 {
        Left
    } else {
        Right
    }
}

#[test]
fn early_steps_are_forgiven_but_never_make_anyone_faster() {
    let mut w = World::new();
    let [host] = humans();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);

    w.step(run, &host, pace(1), 1).unwrap();
    w.wait_slots(STEP_SLOTS - EARLY_SLOTS - 1);
    fails_with(w.step(run, &host, pace(2), 2), "TooSoon");
    w.wait_slots(1);
    w.step(run, &host, pace(2), 2).unwrap();
    // The early step is made up for: the third is due at its usual time.
    assert_eq!(
        w.player(run, &host).next_action_slot,
        w.slot() + EARLY_SLOTS + STEP_SLOTS
    );

    // Trying in every slot for two seconds is still 5 tiles a second.
    let before = w.player(run, &host).last_action;
    let mut number = before;
    for _ in 0..2 * SLOTS_PER_SECOND {
        w.wait_slots(1);
        if w.step(run, &host, pace(number + 1), number + 1).is_ok() {
            number += 1;
        }
    }
    assert_eq!(number - before, 10);
}

#[test]
fn an_old_step_never_counts_twice() {
    let mut w = World::new();
    let [host] = humans();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.step(run, &host, Left, 5).unwrap();
    w.wait_slots(STEP_SLOTS);
    fails_with(w.step(run, &host, Right, 5), "OldAction");
    fails_with(w.step(run, &host, Right, 4), "OldAction");
    w.step(run, &host, Right, 6).unwrap();
}

#[test]
fn nobody_moves_another_player() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    let theft = instruction(
        pawnished::accounts::MovePlayer {
            session: guest.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        pawnished::instruction::MovePlayer {
            direction: Left,
            number: 1,
        },
    );
    fails_with(w.send_to(Ephemeral, theft, &[&guest]), "ConstraintHasOne");
}

#[test]
fn a_run_cannot_be_swapped_for_one_that_is_still_going() {
    let mut w = World::new();
    let [host, other] = humans();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    let another = w.play(RoomSize::Solo, &[other.insecure_clone()]);
    let swapped = instruction(
        pawnished::accounts::MovePlayer {
            session: host.pubkey(),
            run: another,
            monsters: monsters_address(&another),
            player: player_address(&run, &host.pubkey()),
        },
        pawnished::instruction::MovePlayer {
            direction: Left,
            number: 1,
        },
    );
    fails_with(w.send_to(Ephemeral, swapped, &[&host]), "ConstraintHasOne");
}

#[test]
fn nobody_walks_once_time_is_up() {
    let mut w = World::new();
    let [host] = humans();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    let end = w.read::<Run>(Ephemeral, &run).ends_at_slot;
    w.wait_slots(end - w.slot() - 1);
    w.step(run, &host, pace(1), 1).unwrap();
    w.wait_slots(1);
    fails_with(w.step(run, &host, pace(2), 2), "NotRunning");
}
