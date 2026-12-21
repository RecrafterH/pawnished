mod common;

use {
    common::*,
    pawnished::{accounts, instruction as ix, CUT_PERCENT, HELLER},
};

const HERO: Hero = Hero::Garrick;
/// What the hero has won inside before they walk out.
const WON: u64 = 20 * HELLER;

/// A solo run that the host leaves through the gate just before time is
/// up, with `won` in hand, and that is paid out on Solana. Returns the toll.
fn walk_out_with(w: &mut World, host: &Keypair, won: u64) -> u64 {
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    let state: Run = w.read(Ephemeral, &run);
    w.svm.warp_to_slot(state.ends_at_slot - 1);
    w.set_player(run, host, |player| player.heller = won);
    w.spirit_away(run, host);
    let toll = w.toll_due(run, host);
    w.bring_home(run, &[host.pubkey()]);
    toll
}

#[test]
fn going_down_with_a_debtor_opens_their_contract() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();

    let contract = w.contract(&host.pubkey(), HERO);
    assert_eq!((contract.wallet, contract.hero), (host.pubkey(), HERO));
    assert_eq!((contract.repaid, contract.owed()), (0, HERO.debt()));
    // The guest went down with Wren, and owes on hers.
    assert_eq!(
        w.contract(&guest.pubkey(), Hero::Wren).owed(),
        Hero::Wren.debt()
    );
}

#[test]
fn the_usurer_takes_a_cut_of_the_profit_toward_the_contract() {
    let mut w = World::new();
    let host = Keypair::new();
    let vault = w.heller(&vault_address());
    let supply = w.supply();
    let toll = walk_out_with(&mut w, &host, WON);

    let cut = (WON - toll) * CUT_PERCENT / 100;
    assert!(cut > 0);
    assert_eq!(w.pocket(&host.pubkey()), POCKET + WON - toll - cut);
    assert_eq!(w.contract(&host.pubkey(), HERO).repaid, cut);
    // It went to the vault, with what the run did not pay out. The host's
    // pocket money came into being when they sat down.
    let burned = supply + POCKET - w.supply();
    assert_eq!(
        w.heller(&vault_address()),
        vault - WON + toll + cut - burned
    );
}

#[test]
fn a_run_without_profit_pays_him_nothing() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.played_out(&host);
    let team = w.team.pubkey();
    w.close(run, &host.pubkey(), team).unwrap();

    assert!(w.pocket(&host.pubkey()) < POCKET);
    assert_eq!(w.contract(&host.pubkey(), HERO).repaid, 0);
}

#[test]
fn it_counts_up_over_the_runs() {
    let mut w = World::new();
    let host = Keypair::new();
    let first = walk_out_with(&mut w, &host, WON);
    let second = walk_out_with(&mut w, &host, WON);

    let cuts = [first, second].map(|toll| (WON - toll) * CUT_PERCENT / 100);
    assert_eq!(w.contract(&host.pubkey(), HERO).repaid, cuts[0] + cuts[1]);
}

#[test]
fn he_takes_no_more_than_is_owed_and_nothing_from_the_redeemed() {
    let mut w = World::new();
    let host = Keypair::new();
    walk_out_with(&mut w, &host, WON);
    w.set_repaid(&host.pubkey(), HERO, HERO.debt() - 1);

    let before = w.pocket(&host.pubkey());
    let toll = walk_out_with(&mut w, &host, WON);
    assert_eq!(w.pocket(&host.pubkey()), before + WON - toll - 1);
    assert_eq!(w.contract(&host.pubkey(), HERO).owed(), 0);

    let before = w.pocket(&host.pubkey());
    let toll = walk_out_with(&mut w, &host, WON);
    assert_eq!(w.pocket(&host.pubkey()), before + WON - toll);
    assert_eq!(w.contract(&host.pubkey(), HERO).repaid, HERO.debt());
}

#[test]
fn a_wallet_pays_its_debtor_off_at_his_stall() {
    let mut w = World::new();
    let host = Keypair::new();
    walk_out_with(&mut w, &host, 0);
    let (pocket, vault) = (w.pocket(&host.pubkey()), w.heller(&vault_address()));

    w.repay(&host, HERO, 3 * HELLER).unwrap();
    assert_eq!(w.contract(&host.pubkey(), HERO).repaid, 3 * HELLER);
    assert_eq!(w.pocket(&host.pubkey()), pocket - 3 * HELLER);
    assert_eq!(w.heller(&vault_address()), vault + 3 * HELLER);
}

#[test]
fn what_is_more_than_they_owe_stays_with_the_wallet() {
    let mut w = World::new();
    let host = Keypair::new();
    walk_out_with(&mut w, &host, 0);
    w.set_repaid(&host.pubkey(), HERO, HERO.debt() - 2 * HELLER);
    let pocket = w.pocket(&host.pubkey());

    w.repay(&host, HERO, 50 * HELLER).unwrap();
    assert_eq!(w.pocket(&host.pubkey()), pocket - 2 * HELLER);
    assert_eq!(w.contract(&host.pubkey(), HERO).owed(), 0);
    fails_with(w.repay(&host, HERO, HELLER), "NothingOwed");
}

#[test]
fn nobody_pays_into_a_contract_that_is_not_theirs() {
    let mut w = World::new();
    let [host, other] = humans();
    walk_out_with(&mut w, &host, 0);
    walk_out_with(&mut w, &other, 0);

    let theirs = accounts::Repay {
        wallet: other.pubkey(),
        contract: contract_address(&host.pubkey(), HERO),
        wallet_heller: w.heller_address(&other.pubkey()),
        vault: vault_address(),
        token_program: anchor_spl::token::ID,
    };
    fails_with(
        w.send(theirs, ix::Repay { amount: HELLER }, &other),
        "ConstraintHasOne",
    );
    // Nor before they have ever gone down with that debtor.
    assert!(w.repay(&host, Hero::Mags, HELLER).is_err());
}
