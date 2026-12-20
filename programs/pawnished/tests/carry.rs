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
