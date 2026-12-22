mod common;

use {
    common::*,
    pawnished::{
        accounts, instruction as ix, Asked, ERRAND_REFUND_PERCENT, ERRAND_SEALED_SECONDS,
        TOLL_BURN_PERCENT,
    },
};

/// One hero alone on the squad map who took an errand in the lobby. It is
/// sealed, and the oracle has drawn its job.
fn on_an_errand() -> (World, Keypair, Pubkey) {
    let mut w = World::new();
    let host = Keypair::new();
    let wallet = host.pubkey();
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.take_errand(run, &wallet).unwrap();
    w.send_errand(run, &wallet).unwrap();
    w.start(run, &host).unwrap();
    let player = player_address(&run, &wallet);
    w.delegate(run, player).unwrap();
    w.begin(run, &[player]).unwrap();
    w.line_up(run);
    w.seal_errand(run, &wallet).unwrap();
    w.answer();
    (w, host, run)
}

/// Walks the hero out through the gate with the dust of one slime, opens
/// their errand and brings the run home. Returns the toll they paid.
fn out_and_home(w: &mut World, host: &Keypair, run: Pubkey) -> u64 {
    hunt(w, run, host, NEAR);
    wait_at_the_gate(w, run, host, 60);
    let toll = w.toll_due(run, host);
    w.leave_run(run, host, 0).unwrap();
    w.open_errand(run, &host.pubkey(), host).unwrap();
    w.settle(run).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();
    toll
}

/// What `close_player` owes a hero who is back on Solana, before any errand.
fn owed(w: &World, run: Pubkey, wallet: &Pubkey) -> u64 {
    let state: Run = w.read(Base, &run);
    let player: PlayerState = w.read(Base, &player_address(&run, wallet));
    let monsters: Monsters = w.read(Base, &monsters_address(&run));
    state.payout(&player, &monsters).0
}

#[test]
fn only_its_reader_sees_a_sealed_errand() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();

    let mine = w
        .errand_shown_to(run, &wallet, wallet)
        .expect("the reader is shown it");
    assert!(mine.job.is_some() && mine.sealed_at.is_some());
    assert_eq!((mine.run, mine.wallet, mine.reader), (run, wallet, wallet));

    let rival = Keypair::new().pubkey();
    assert!(w.errand_shown_to(run, &wallet, rival).is_none());
    // Nor is it shown to someone who has not said who they are.
    assert!(w
        .svm
        .get_account_for(Ephemeral, &errand_address(&run, &wallet))
        .is_none());
}

#[test]
fn the_key_that_plays_the_hero_is_the_reader() {
    let mut w = World::new();
    let (host, session) = (Keypair::new(), Keypair::new());
    let run = w
        .create_with(&host, RoomSize::Squad, PURSE, session.pubkey())
        .unwrap();
    w.take_errand(run, &host.pubkey()).unwrap();
    w.send_errand(run, &host.pubkey()).unwrap();
    w.seal_errand(run, &host.pubkey()).unwrap();
    w.answer();

    assert!(w
        .errand_shown_to(run, &host.pubkey(), session.pubkey())
        .is_some());
    assert!(w
        .errand_shown_to(run, &host.pubkey(), host.pubkey())
        .is_none());
}

#[test]
fn an_errand_is_taken_in_the_lobby_and_by_whoever_paid_for_the_seat() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    let stranger = Keypair::new();
    w.svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();
    fails_with(
        w.take_errand_as(&stranger, run, &host.pubkey()),
        "WrongRentPayer",
    );

    // Once it is known how a run went, nobody takes an errand for it.
    let (mut w, host, run) = alone();
    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();
    fails_with(w.take_errand(run, &host.pubkey()), "NotInLobby");
}

#[test]
fn an_errand_is_sealed_once_and_keeps_its_job() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    let job = w.errand_shown_to(run, &wallet, wallet).unwrap().job;
    fails_with(w.seal_errand(run, &wallet), "ErrandSealed");
    w.answer();
    assert_eq!(w.errand_shown_to(run, &wallet, wallet).unwrap().job, job);
}

#[test]
fn nobody_but_the_oracle_deals_a_job() {
    let (mut w, host, run) = on_an_errand();
    let stranger = Keypair::new();
    let deal = instruction(
        accounts::DealErrand {
            vrf_program_identity: stranger.pubkey(),
            errand: errand_address(&run, &host.pubkey()),
        },
        ix::DealErrand {
            randomness: [0; 32],
        },
    );
    assert!(w.send_to(Ephemeral, deal, &[&stranger]).is_err());
}

#[test]
fn only_its_reader_opens_an_errand_before_its_time() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    let stranger = Keypair::new();
    fails_with(w.open_errand(run, &wallet, &stranger), "ErrandNotYours");

    w.open_errand(run, &wallet, &host).unwrap();
    // Back on Solana it is anyone's to read, and the permission is gone.
    let opened: Errand = w.read(Base, &errand_address(&run, &wallet));
    assert!(opened.job.is_some());
}

#[test]
fn anyone_opens_an_errand_that_was_left_sealed() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    let stranger = Keypair::new();
    w.wait_seconds_on_the_rollup(ERRAND_SEALED_SECONDS);
    w.open_errand(run, &wallet, &stranger).unwrap();
    assert!(w
        .read::<Errand>(Base, &errand_address(&run, &wallet))
        .job
        .is_some());
}

#[test]
fn an_errand_done_gives_the_toll_back() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    // The squad map asks for two of its four chests.
    w.set_job(run, &wallet, Job::Locksmith);
    w.set_player(run, &host, |player| player.deeds.chests = 2);
    let toll = out_and_home(&mut w, &host, run);
    let (had, home, supply) = (w.pocket(&wallet), owed(&w, run, &wallet), w.supply());
    // The toll left a fifth of what was made on top of the purse.
    assert!(home > PURSE);
    w.close_on_an_errand(run, &wallet).unwrap();

    let burned = toll * TOLL_BURN_PERCENT / 100;
    let back = (toll - burned).min(PURSE * ERRAND_REFUND_PERCENT / 100);
    assert!(back > 0);
    // What comes back is profit like the rest, and the Usurer takes his cut of it all.
    let cut = (home + back - PURSE) * pawnished::CUT_PERCENT / 100;
    assert_eq!(w.pocket(&wallet), had + home + back - cut);
    // The wallet's note says which run it was and what it paid back.
    let asked: Asked = w.read(Base, &asked_address(&wallet));
    assert_eq!((asked.run, asked.back), (run, back));
    // The errand is closed with the player, and nothing that was burned comes back.
    assert_eq!(w.balance(&errand_address(&run, &wallet)), 0);
    assert!(supply - w.supply() >= burned);
    // Toll, refund and cut: not a HELLER made or lost on the way.
    assert_eq!(all_heller(&w, run, &[wallet]), w.supply());
}

#[test]
fn an_errand_not_done_pays_nothing() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    w.set_job(run, &wallet, Job::Kingslayer);
    out_and_home(&mut w, &host, run);
    let (had, home) = (w.pocket(&wallet), owed(&w, run, &wallet));
    w.close_on_an_errand(run, &wallet).unwrap();
    // Only the Usurer's cut of the profit comes off; the errand adds nothing.
    let cut = (home - PURSE) * pawnished::CUT_PERCENT / 100;
    assert_eq!(w.pocket(&wallet), had + home - cut);
    let asked: Asked = w.read(Base, &asked_address(&wallet));
    assert_eq!((asked.run, asked.back), (run, 0));
    assert_eq!(w.balance(&errand_address(&run, &wallet)), 0);
}

#[test]
fn a_hero_who_falls_gets_nothing_for_their_errand() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    // Done, but for the walking out.
    w.set_job(run, &wallet, Job::Locksmith);
    w.set_player(run, &host, |player| player.deeds.chests = 2);
    fall(&mut w, run, &host);
    w.open_errand(run, &wallet, &host).unwrap();
    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &wallet).unwrap();
    let (had, home) = (w.pocket(&wallet), owed(&w, run, &wallet));
    w.close_on_an_errand(run, &wallet).unwrap();
    assert_eq!(w.pocket(&wallet), had + home);
}

#[test]
fn nobody_is_paid_for_someone_elses_errand() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    w.take_errand(run, &guest.pubkey()).unwrap();
    w.send_errand(run, &guest.pubkey()).unwrap();
    w.start(run, &host).unwrap();
    let players = [&host, &guest].map(|p| player_address(&run, &p.pubkey()));
    for player in players {
        w.delegate(run, player).unwrap();
    }
    w.begin(run, &players).unwrap();
    w.seal_errand(run, &guest.pubkey()).unwrap();
    w.answer();
    w.open_errand(run, &guest.pubkey(), &guest).unwrap();
    w.set_monsters(run, |monsters| monsters.health = [u16::MAX; 8]);
    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();

    let theirs = errand_address(&run, &guest.pubkey());
    fails_with(w.close_naming(run, &host.pubkey(), theirs), "WrongPlayers");
}

#[test]
fn an_errand_goes_with_its_players_payout_and_is_never_thrown_away_early() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    out_and_home(&mut w, &host, run);
    let team = w.team.insecure_clone();
    let errand = errand_address(&run, &wallet);
    let drop = accounts::DropErrand {
        errand,
        player: player_address(&run, &wallet),
        rent: team.pubkey(),
    };
    // Not while the player could still be paid for it.
    let early = accounts::DropErrand { ..drop.clone() };
    fails_with(w.send(early, ix::DropErrand {}, &team), "NotOver");

    // The payout reads it and closes it: nothing is left to throw away.
    w.close_on_an_errand(run, &wallet).unwrap();
    assert_eq!(w.balance(&errand), 0);
    assert!(w.send(drop, ix::DropErrand {}, &team).is_err());
}

#[test]
fn a_kill_that_leaves_loot_is_counted() {
    let (mut w, host, run) = on_an_errand();
    hunt(&mut w, run, &host, NEAR);
    let deeds = w.player(run, &host).deeds;
    assert!(deeds.kills > 0);
    assert_eq!((deeds.chests, deeds.rivals, deeds.master), (0, 0, false));
}

#[test]
fn nobody_alone_is_asked_for_a_rival() {
    assert!(!Job::dealt(true, None).contains(&Job::Rival));
    assert!(Job::dealt(false, None).contains(&Job::Rival));
}

#[test]
fn no_errand_is_dealt_twice_in_a_row() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    w.set_job(run, &wallet, Job::Smith);
    out_and_home(&mut w, &host, run);
    w.close_on_an_errand(run, &wallet).unwrap();
    let asked: Asked = w.read(Base, &asked_address(&wallet));
    assert_eq!(asked.job, Some(Job::Smith));

    // The next errand knows it, and the draw leaves it out whatever the dice say.
    let next = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.take_errand(next, &wallet).unwrap();
    let errand: Errand = w.read(Base, &errand_address(&next, &wallet));
    assert_eq!(errand.last, Some(Job::Smith));
    assert!(!Job::dealt(errand.alone, errand.last).contains(&Job::Smith));
    assert_eq!(
        Job::dealt(errand.alone, errand.last).len(),
        Job::ALL.len() - 1
    );
}

#[test]
fn the_note_of_the_last_errand_is_the_wallets_own() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    out_and_home(&mut w, &host, run);
    // Another wallet's note in its place is turned away.
    let other = Keypair::new();
    let room = w.create(&other, RoomSize::Squad, PURSE).unwrap();
    w.take_errand(room, &other.pubkey()).unwrap();
    let team = w.team.insecure_clone();
    let mut close = instruction(w.closing(run, &wallet, team.pubkey()), ix::ClosePlayer {});
    close
        .accounts
        .push(AccountMeta::new(errand_address(&run, &wallet), false));
    close
        .accounts
        .push(AccountMeta::new(asked_address(&other.pubkey()), false));
    assert!(w.send_to(Base, close, &[&team]).is_err());
}

#[test]
fn nobody_pays_a_player_out_past_an_errand_that_is_still_out() {
    let (mut w, host, run) = on_an_errand();
    let wallet = host.pubkey();
    hunt(&mut w, run, &host, NEAR);
    wait_at_the_gate(&mut w, run, &host, 60);
    w.leave_run(run, &host, 0).unwrap();
    // The errand is not opened, and stays on the private rollup.
    w.settle(run).unwrap();
    w.settle_player(run, &wallet).unwrap();
    let team = w.team.insecure_clone();
    fails_with(w.close(run, &wallet, team.pubkey()), "ErrandOut");
    // Leaving its address out is turned away as well.
    let bare = instruction(w.closing(run, &wallet, team.pubkey()), ix::ClosePlayer {});
    fails_with(w.send_to(Base, bare, &[&team]), "WrongPlayers");
    // Long after the run the player is paid without it.
    w.wait_seconds(pawnished::ERRAND_WAIT_SECONDS);
    w.close(run, &wallet, team.pubkey()).unwrap();
    assert!(w.pocket(&wallet) > 0);
}
