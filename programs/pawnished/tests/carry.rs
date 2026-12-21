mod common;

use {
    anchor_spl::token_interface::spl_token_2022::{
        extension::StateWithExtensions, state::Account as TokenAccount,
    },
    common::*,
    pawnished::HELLER,
};

/// How many of a ticket a wallet holds.
fn held(w: &World, wallet: &Pubkey, mint: &Pubkey) -> u64 {
    let Some(account) = w.svm.get_account_for(Base, &ticket_address(wallet, mint)) else {
        return 0;
    };
    StateWithExtensions::<TokenAccount>::unpack(&account.data)
        .unwrap()
        .base
        .amount
}

#[test]
fn a_guests_heller_goes_to_the_wallet_they_sign_in_with() {
    let mut w = World::new();
    let [guest, own] = humans();
    w.claim(&guest).unwrap();
    let had = w.pocket(&guest.pubkey());
    assert!(had > 0);
    // The wallet they sign in with has never held a coin.
    w.carry_heller(&guest, &own.pubkey()).unwrap();
    assert_eq!(
        (w.pocket(&guest.pubkey()), w.pocket(&own.pubkey())),
        (0, had)
    );
}

#[test]
fn it_comes_on_top_of_what_that_wallet_holds() {
    let mut w = World::new();
    let [guest, own] = humans();
    w.claim(&guest).unwrap();
    w.claim(&own).unwrap();
    let (theirs, mine) = (w.pocket(&guest.pubkey()), w.pocket(&own.pubkey()));
    w.carry_heller(&guest, &own.pubkey()).unwrap();
    assert_eq!(w.pocket(&own.pubkey()), theirs + mine);
}

#[test]
fn a_guests_ticket_goes_with_them_and_is_worn_from_the_new_wallet() {
    let mut w = World::new();
    let [guest, own] = humans();
    let mint = found(&mut w, &guest, Gear::Ring);
    w.carry_ticket(&guest, &own.pubkey(), &mint).unwrap();
    assert_eq!(
        (
            held(&w, &guest.pubkey(), &mint),
            held(&w, &own.pubkey(), &mint)
        ),
        (0, 1)
    );

    w.shown = vec![mint];
    let run = w.play(RoomSize::Solo, &[own.insecure_clone()]);
    assert_eq!(w.player(run, &own).worn[0], Gear::Ring);
}

#[test]
fn a_ticket_on_offer_stays_where_it_is() {
    let mut w = World::new();
    let [guest, own] = humans();
    let mint = found(&mut w, &guest, Gear::Ring);
    w.list(&guest, &mint, 40 * HELLER).unwrap();
    fails_with(w.carry_ticket(&guest, &own.pubkey(), &mint), "OnOffer");
}

#[test]
fn nobody_carries_off_what_is_not_theirs() {
    let mut w = World::new();
    let [guest, thief] = humans();
    w.claim(&guest).unwrap();
    let mint = found(&mut w, &guest, Gear::Ring);
    let had = w.pocket(&guest.pubkey());

    // A thief who signs as themselves finds none of it under their name.
    assert!(w.carry_ticket(&thief, &thief.pubkey(), &mint).is_err());
    let stolen = instruction(
        pawnished::accounts::CarryHeller {
            payer: w.team.pubkey(),
            guest: thief.pubkey(),
            wallet: w.team.pubkey(),
            bank: bank_address(),
            mint: w.mint,
            guest_heller: w.heller_address(&guest.pubkey()),
            wallet_heller: w.heller_address(&w.team.pubkey()),
            token_program: anchor_spl::token::ID,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: anchor_lang::system_program::ID,
        },
        pawnished::instruction::CarryHeller {},
    );
    let team = w.team.insecure_clone();
    fails_with(
        w.send_to(Base, stolen, &[&team, &thief]),
        "ConstraintTokenOwner",
    );
    assert_eq!(w.pocket(&guest.pubkey()), had);
    assert_eq!(held(&w, &guest.pubkey(), &mint), 1);
}

#[test]
fn nothing_is_carried_to_the_wallet_it_is_in() {
    let mut w = World::new();
    let [guest, _] = humans();
    w.claim(&guest).unwrap();
    fails_with(
        w.carry_heller(&guest, &guest.pubkey()),
        "ConstraintDuplicateMutableAccount",
    );
}

#[test]
fn what_a_guest_paid_on_a_debtor_counts_for_the_wallet_they_sign_in_with() {
    let mut w = World::new();
    let [guest, own] = humans();
    w.play(RoomSize::Solo, &[guest.insecure_clone()]);
    w.play(RoomSize::Solo, &[own.insecure_clone()]);
    w.repay(&guest, Hero::Garrick, 8 * HELLER).unwrap();
    w.repay(&own, Hero::Garrick, 3 * HELLER).unwrap();
    w.carry_debtor(&guest, &own.pubkey(), Hero::Garrick)
        .unwrap();
    assert_eq!(w.contract(&own.pubkey(), Hero::Garrick).repaid, 11 * HELLER);
    // It moved: carrying it again counts nothing twice.
    assert_eq!(w.contract(&guest.pubkey(), Hero::Garrick).repaid, 0);
    w.carry_debtor(&guest, &own.pubkey(), Hero::Garrick)
        .unwrap();
    assert_eq!(w.contract(&own.pubkey(), Hero::Garrick).repaid, 11 * HELLER);
}

#[test]
fn a_debtor_never_counts_as_more_than_paid_off() {
    let mut w = World::new();
    let [guest, own] = humans();
    w.play(RoomSize::Solo, &[guest.insecure_clone()]);
    w.play(RoomSize::Solo, &[own.insecure_clone()]);
    let debt = Hero::Garrick.debt();
    w.set_repaid(&guest.pubkey(), Hero::Garrick, debt - HELLER);
    w.set_repaid(&own.pubkey(), Hero::Garrick, 2 * HELLER);
    w.carry_debtor(&guest, &own.pubkey(), Hero::Garrick)
        .unwrap();
    let contract = w.contract(&own.pubkey(), Hero::Garrick);
    assert_eq!((contract.repaid, contract.owed()), (debt, 0));
}

#[test]
fn a_debtor_the_wallet_never_went_down_with_is_opened_for_it() {
    let mut w = World::new();
    let [guest, own] = humans();
    w.play(RoomSize::Solo, &[guest.insecure_clone()]);
    w.repay(&guest, Hero::Garrick, 5 * HELLER).unwrap();
    w.carry_debtor(&guest, &own.pubkey(), Hero::Garrick)
        .unwrap();
    let contract = w.contract(&own.pubkey(), Hero::Garrick);
    assert_eq!(
        (contract.wallet, contract.hero, contract.repaid),
        (own.pubkey(), Hero::Garrick, 5 * HELLER)
    );
}

#[test]
fn nobody_carries_a_debtor_that_is_not_theirs_or_to_the_same_wallet() {
    let mut w = World::new();
    let [guest, thief] = humans();
    w.play(RoomSize::Solo, &[guest.insecure_clone()]);
    w.repay(&guest, Hero::Garrick, 5 * HELLER).unwrap();
    // A thief who signs as themselves has no payments under their name.
    assert!(w
        .carry_debtor(&thief, &thief.pubkey(), Hero::Garrick)
        .is_err());
    fails_with(
        w.carry_debtor(&guest, &guest.pubkey(), Hero::Garrick),
        "ConstraintDuplicateMutableAccount",
    );
    assert_eq!(
        w.contract(&guest.pubkey(), Hero::Garrick).repaid,
        5 * HELLER
    );
}

#[test]
fn a_guests_bag_goes_with_them_as_far_as_there_is_room() {
    let mut w = World::new();
    let [guest, own] = humans();
    w.stock_up(&guest, [2, 0, 9], [1, 0, 0, 0]).unwrap();
    w.stock_up(&own, [0, 0, 4], [0; 4]).unwrap();
    w.carry_bag(&guest, &own.pubkey()).unwrap();
    let (theirs, mine) = (w.bag(&guest.pubkey()), w.bag(&own.pubkey()));
    assert_eq!((mine.potions, mine.wares), ([2, 0, 9], [1, 0, 0, 0]));
    // What did not fit stays in the guest's bag.
    assert_eq!((theirs.potions, theirs.wares), ([0, 0, 4], [0; 4]));
}

#[test]
fn a_bag_is_opened_for_a_wallet_that_never_bought_anything() {
    let mut w = World::new();
    let [guest, own] = humans();
    w.stock_up(&guest, [1, 1, 0], [0, 2, 0, 0]).unwrap();
    w.carry_bag(&guest, &own.pubkey()).unwrap();
    let bag = w.bag(&own.pubkey());
    assert_eq!(
        (bag.wallet, bag.potions, bag.wares),
        (own.pubkey(), [1, 1, 0], [0, 2, 0, 0])
    );
    fails_with(
        w.carry_bag(&guest, &guest.pubkey()),
        "ConstraintDuplicateMutableAccount",
    );
}
