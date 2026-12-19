mod common;

use {common::*, pawnished::HELLER};

/// What the hero has won inside before they walk out.
const WON: u64 = 20 * HELLER;

/// A solo run that the host leaves through the gate just before time is
/// up, with `won` in hand and `loan` out, and that is paid out on Solana.
fn walk_out_with(w: &mut World, host: &Keypair, won: u64, loan: u64) {
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    let state: Run = w.read(Ephemeral, &run);
    w.svm.warp_to_slot(state.ends_at_slot - 1);
    w.set_player(run, host, |player| {
        player.heller = won;
        player.borrowed = loan;
        player.borrowed_at_slot = state.ends_at_slot - 1;
    });
    w.spirit_away(run, host);
    w.bring_home(run, &[host.pubkey()]);
}

#[test]
fn going_down_opens_a_wallets_record_and_a_second_run_keeps_it() {
    let mut w = World::new();
    let host = Keypair::new();
    walk_out_with(&mut w, &host, WON, 0);
    let first = w.record(&host.pubkey());
    assert_eq!((first.wallet, first.runs), (host.pubkey(), 1));

    walk_out_with(&mut w, &host, WON, 0);
    let second = w.record(&host.pubkey());
    assert_eq!((second.runs, second.escapes), (2, 2));
    assert_eq!(second.won, 2 * first.won);
}

#[test]
fn a_run_walked_out_of_counts_what_reached_the_wallet() {
    let mut w = World::new();
    let host = Keypair::new();
    walk_out_with(&mut w, &host, WON, 0);

    let record = w.record(&host.pubkey());
    // The toll and the Usurer's cut are gone before it is counted.
    assert_eq!(record.won, w.pocket(&host.pubkey()) - POCKET);
    assert!(record.won > 0 && record.won < WON);
    assert_eq!((record.escapes, record.lost, record.collected), (1, 0, 0));
}

#[test]
fn a_run_nobody_walks_out_of_counts_the_purse_that_stayed() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.played_out(&host);
    w.close(run, &host.pubkey(), w.team.pubkey()).unwrap();

    let record = w.record(&host.pubkey());
    assert_eq!((record.runs, record.escapes, record.won), (1, 0, 0));
    assert_eq!(record.lost, POCKET - w.pocket(&host.pubkey()));
    assert!(record.lost > 0);
}

#[test]
fn the_largest_loan_carried_out_is_kept() {
    let mut w = World::new();
    let host = Keypair::new();
    walk_out_with(&mut w, &host, WON, 10 * HELLER);
    walk_out_with(&mut w, &host, WON, 4 * HELLER);
    assert_eq!(w.record(&host.pubkey()).biggest_loan, 10 * HELLER);
}

#[test]
fn nobody_can_have_a_run_written_on_another_wallets_record() {
    let mut w = World::new();
    let [host, other] = humans();
    walk_out_with(&mut w, &other, WON, 0);
    let run = w.played_out(&host);

    let theirs = pawnished::accounts::ClosePlayer {
        record: record_address(&other.pubkey()),
        ..w.closing(run, &host.pubkey(), w.team.pubkey())
    };
    fails_with(w.close_with(theirs), "ConstraintSeeds");
    assert_eq!(w.record(&other.pubkey()).runs, 1);
}
