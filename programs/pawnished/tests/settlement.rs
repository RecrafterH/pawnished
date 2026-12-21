mod common;

use {
    common::*,
    ephemeral_rollups_sdk::consts::{MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID},
    pawnished::{accounts, instruction as ix, MAX_TICKS_PER_CALL, SLOTS_PER_SECOND, START_SECONDS},
    Direction::{Down, Right},
};

/// What Solana charges the team for a transaction it signs alone.
const FEE: u64 = 5_000;

fn is_ours(w: &World, address: &Pubkey) -> bool {
    let account = w.svm.get_account_for(Base, address).unwrap();
    account.owner == pawnished::id()
}

fn is_gone(w: &World, address: &Pubkey) -> bool {
    w.svm
        .get_account_for(Base, address)
        .is_none_or(|a| a.lamports == 0)
}

#[test]
fn a_run_goes_back_to_solana_when_time_is_up() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    let monsters = monsters_address(&run);
    let players = [&host, &guest].map(|p| player_address(&run, &p.pubkey()));
    w.step(run, &host, Right, 1).unwrap();
    // A slime waits beside every spawn. The run only lasts if someone gets
    // out of its sight.
    retreat(&mut w, run, &guest);
    // And if they are tough enough to outlast the hounds.
    w.set_monsters(run, |monsters| monsters.health = [u16::MAX; 8]);

    let ends = w.read::<Run>(Ephemeral, &run).ends_at_slot;
    w.catch_up(run);
    fails_with(w.settle(run), "NotOver");
    fails_with(w.settle_player(run, &host.pubkey()), "NotOver");
    w.svm.warp_to_slot(ends - 1);
    w.catch_up(run);
    fails_with(w.settle(run), "NotOver");

    w.svm.warp_to_slot(ends);
    w.settle(run).unwrap();
    assert!(is_ours(&w, &run) && is_ours(&w, &monsters));
    assert_eq!(w.read::<Run>(Base, &run).phase, Phase::Ended);
    // Three minutes and the hounds' forty-five seconds, at four ticks a second.
    assert_eq!(w.read::<Monsters>(Base, &monsters).ticks, 900);
    assert!(!is_ours(&w, &players[0]));

    for who in [&guest, &host] {
        w.settle_player(run, &who.pubkey()).unwrap();
    }
    assert!(players.iter().all(|p| is_ours(&w, p)));
    let home: PlayerState = w.read(Base, &players[0]);
    assert_eq!((home.x, home.y, home.last_action), (7, 4, 1));
}

#[test]
fn the_last_ticks_are_played_before_a_run_ends() {
    let (mut w, _, run) = alone();
    let ends = w.read::<Run>(Ephemeral, &run).ends_at_slot;
    w.svm.warp_to_slot(ends + 500);

    // Settling plays up to eight ticks itself. A run that is further behind
    // needs tick_run first, and nothing is written until it is level.
    fails_with(w.settle(run), "TicksBehind");
    assert_eq!(w.monsters(run).ticks, 0);
    let total = w.read::<Run>(Ephemeral, &run).ticks_at(ends);
    while w.monsters(run).ticks < total - MAX_TICKS_PER_CALL {
        w.tick(run).unwrap();
    }
    w.settle(run).unwrap();
    let home: Monsters = w.read(Base, &monsters_address(&run));
    assert_eq!(home.ticks, total);
}

#[test]
fn a_run_ends_early_once_nobody_is_left() {
    let (mut w, host, run) = slime_at_their_feet();
    fails_with(w.settle(run), "NotOver");
    while !w.monsters(run).is_dead(0) {
        w.ticks(run, 1);
    }
    // Nobody has to bring the monsters level first: a minute of ticks is
    // owed by now, and they would change nothing.
    w.wait_slots(60 * SLOTS_PER_SECOND);
    assert!(w.slot() < w.read::<Run>(Ephemeral, &run).ends_at_slot);
    w.settle(run).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();
    assert_eq!(w.read::<Run>(Base, &run).phase, Phase::Ended);
}

#[test]
fn one_survivor_keeps_a_run_going() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    // The guest gets out of sight; the host stays beside the slimes at
    // their spawn.
    retreat(&mut w, run, &guest);
    while !w.monsters(run).is_dead(0) {
        w.ticks(run, 1);
    }
    assert!(!w.monsters(run).is_dead(1));
    fails_with(w.settle(run), "NotOver");
}

#[test]
fn settling_needs_every_player() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    w.run_out(run);

    let stranger = Keypair::new();
    let mut settle = instruction(
        accounts::SettleRun {
            payer: stranger.pubkey(),
            run,
            monsters: monsters_address(&run),
            magic_program: MAGIC_PROGRAM_ID,
            magic_context: MAGIC_CONTEXT_ID,
        },
        ix::SettleRun {},
    );
    let players = w.players_of(run);
    settle.accounts.push(players[0].clone());
    fails_with(w.send_to(Ephemeral, settle, &[&stranger]), "WrongPlayers");
    w.settle(run).unwrap();
}

#[test]
fn nothing_happens_in_a_run_that_has_ended() {
    let (mut w, host, run) = alone();
    w.run_out(run);
    w.settle(run).unwrap();

    fails_with(w.settle(run), "InvalidWritableAccount");
    fails_with(w.step(run, &host, Right, 1), "NotRunning");
    // Whatever would write the run or its monsters no longer reaches them.
    fails_with(w.attack(run, &host, Down, 1), "InvalidWritableAccount");
    fails_with(w.tick(run), "InvalidWritableAccount");
    w.settle_player(run, &host.pubkey()).unwrap();
    assert!(w.settle_player(run, &host.pubkey()).is_err());
}

#[test]
fn a_run_that_never_begins_is_called_off() {
    let mut w = World::new();
    let [host, guest] = humans();
    w.wait_seconds(1_000);
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    w.wait_seconds(10);
    w.start(run, &host).unwrap();
    w.delegate(run, player_address(&run, &host.pubkey()))
        .unwrap();

    // The guest never reaches the rollup, so the run cannot begin.
    w.wait_seconds(START_SECONDS - 1);
    fails_with(w.settle(run), "NotOver");
    w.wait_seconds(1);
    w.settle(run).unwrap();
    assert_eq!(w.read::<Run>(Base, &run).phase, Phase::Ended);

    let team = w.team.pubkey();
    w.close(run, &guest.pubkey(), team).unwrap();
    assert!(w.close(run, &host.pubkey(), team).is_err());
    w.settle_player(run, &host.pubkey()).unwrap();
    w.close(run, &host.pubkey(), team).unwrap();
    assert!(is_gone(&w, &run) && is_gone(&w, &monsters_address(&run)));
}

#[test]
fn closing_returns_the_rent_and_the_last_one_closes_the_room() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    let team = w.team.pubkey();
    let players = [&host, &guest].map(|p| player_address(&run, &p.pubkey()));
    w.run_out(run);

    // Nothing closes while it is still on the rollup.
    assert!(w.close(run, &host.pubkey(), team).is_err());
    w.settle(run).unwrap();
    assert!(w.close(run, &host.pubkey(), team).is_err());
    for who in [&host, &guest] {
        w.settle_player(run, &who.pubkey()).unwrap();
    }
    let player_rent = host.pubkey();
    fails_with(
        w.close_with(accounts::ClosePlayer {
            player_rent,
            ..w.closing(run, &host.pubkey(), team)
        }),
        "WrongRentPayer",
    );

    let seat_rent = w.balance(&players[0]);
    let room_rent = [run, monsters_address(&run), escrow_address(&run)]
        .map(|account| w.balance(&account))
        .iter()
        .sum::<u64>();
    let before = w.balance(&team);
    w.close(run, &host.pubkey(), team).unwrap();
    assert!(is_gone(&w, &players[0]) && is_ours(&w, &run));
    assert_eq!(w.balance(&team), before + seat_rent - FEE);

    w.close(run, &guest.pubkey(), team).unwrap();
    assert!(is_gone(&w, &run) && is_gone(&w, &monsters_address(&run)));
    assert_eq!(
        w.balance(&team),
        before + 2 * seat_rent + room_rent - 2 * FEE
    );
    assert!(w.close(run, &guest.pubkey(), team).is_err());
}

#[test]
fn nothing_closes_before_a_run_has_ended() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    let team = w.team.pubkey();
    fails_with(w.close(run, &guest.pubkey(), team), "NotOver");
}

#[test]
fn what_a_hero_earned_comes_home_with_them() {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    w.place(run, &host, merchant(RoomSize::Squad));
    w.sell(run, &host, 0).unwrap();
    let earned = w.player(run, &host).heller;
    assert!(earned > 0);

    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();
    let home: PlayerState = w.read(Base, &player_address(&run, &host.pubkey()));
    assert_eq!(home.heller, earned);
}

#[test]
fn nobody_is_settled_or_paid_a_second_time() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.spirit_away(run, &host);
    w.run_out(run);
    let team = w.team.pubkey();
    w.settle(run).unwrap();
    assert!(w.settle(run).is_err());
    w.settle_player(run, &host.pubkey()).unwrap();
    assert!(w.settle_player(run, &host.pubkey()).is_err());

    w.close(run, &host.pubkey(), team).unwrap();
    let paid = w.pocket(&host.pubkey());
    assert!(w.close(run, &host.pubkey(), team).is_err());
    assert_eq!(w.pocket(&host.pubkey()), paid);
}

#[test]
fn a_hero_only_goes_home_with_their_own_run() {
    let mut w = World::new();
    let [first, second] = humans();
    let ended = w.play(RoomSize::Solo, &[first.insecure_clone()]);
    let going = w.play(RoomSize::Solo, &[second.insecure_clone()]);
    w.run_out(ended);
    w.settle(ended).unwrap();

    let stranger = Keypair::new();
    let settle = instruction(
        accounts::SettlePlayer {
            payer: stranger.pubkey(),
            run: ended,
            player: player_address(&going, &second.pubkey()),
            magic_program: MAGIC_PROGRAM_ID,
            magic_context: MAGIC_CONTEXT_ID,
        },
        ix::SettlePlayer {},
    );
    fails_with(
        w.send_to(Ephemeral, settle, &[&stranger]),
        "ConstraintHasOne",
    );
}

#[test]
fn a_run_is_settled_with_its_own_monsters() {
    let mut w = World::new();
    let [first, second] = humans();
    let run = w.play(RoomSize::Solo, &[first.insecure_clone()]);
    let other = w.play(RoomSize::Solo, &[second.insecure_clone()]);
    w.run_out(run);
    w.run_out(other);

    let stranger = Keypair::new();
    let mut settle = instruction(
        accounts::SettleRun {
            payer: stranger.pubkey(),
            run,
            monsters: monsters_address(&other),
            magic_program: MAGIC_PROGRAM_ID,
            magic_context: MAGIC_CONTEXT_ID,
        },
        ix::SettleRun {},
    );
    settle.accounts.extend(w.players_of(run));
    fails_with(
        w.send_to(Ephemeral, settle, &[&stranger]),
        "ConstraintHasOne",
    );
}

#[test]
fn closing_never_touches_another_run() {
    let mut w = World::new();
    let [first, second] = humans();
    let team = w.team.pubkey();
    let ours = w.played_out(&first);
    let theirs = w.played_out(&second);
    let closing = w.closing(ours, &first.pubkey(), team);
    let honest = || closing;

    let player = player_address(&theirs, &second.pubkey());
    fails_with(
        w.close_with(accounts::ClosePlayer { player, ..honest() }),
        "ConstraintHasOne",
    );
    let monsters = monsters_address(&theirs);
    fails_with(
        w.close_with(accounts::ClosePlayer {
            monsters,
            ..honest()
        }),
        "ConstraintSeeds",
    );
    for thief in [first.pubkey(), second.pubkey()] {
        let run_rent = thief;
        fails_with(
            w.close_with(accounts::ClosePlayer {
                run_rent,
                ..honest()
            }),
            "WrongRentPayer",
        );
    }
    w.close_with(honest()).unwrap();
    assert!(is_ours(&w, &theirs));
}

/// One hero alone, who has borrowed a purse at the Usurer's stall.
fn in_debt() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, first_map(RoomSize::Squad).stalls()[0]);
    w.borrow(run, &host, PURSE).unwrap();
    (w, host, run)
}

#[test]
fn a_run_with_a_loan_ends_with_its_escrow_empty_and_no_heller_made_or_lost() {
    let (mut w, host, run) = in_debt();
    let wallet = host.pubkey();
    // Whatever is burned leaves the supply: nothing else may appear or vanish.
    assert_eq!(all_heller(&w, run, &[wallet]), w.supply());
    wait_at_the_gate(&mut w, run, &host, 10);
    w.leave_run(run, &host, 0).unwrap();
    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &wallet).unwrap();
    w.close(run, &wallet, w.team.pubkey()).unwrap();
    assert!(is_gone(&w, &escrow_address(&run)));
    assert_eq!(all_heller(&w, run, &[wallet]), w.supply());
}

#[test]
fn a_run_its_hero_never_leaves_ends_with_its_escrow_empty_and_no_heller_made_or_lost() {
    let (mut w, host, run) = in_debt();
    let wallet = host.pubkey();
    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &wallet).unwrap();
    w.close(run, &wallet, w.team.pubkey()).unwrap();
    assert!(is_gone(&w, &escrow_address(&run)));
    assert_eq!(all_heller(&w, run, &[wallet]), w.supply());
}
