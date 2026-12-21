mod common;

use {
    anchor_lang::AccountSerialize,
    anchor_spl::token_interface::spl_token_2022::{
        extension::StateWithExtensions, state::Account as TokenAccount,
    },
    common::*,
    pawnished::{
        Charges, Exchange, Listing, EXCHANGE_FEE_PERCENT, HELLER, PIKE_A_RUN, PIKE_CHARGES,
        SCRAP_PRICE,
    },
};

const PRICE: u64 = 40 * HELLER;

/// A seller with a ring on the Pawn Exchange for `PRICE`, and someone to buy it.
fn listed() -> (World, Keypair, Keypair, Pubkey) {
    let mut w = World::new();
    let [seller, buyer] = humans();
    let mint = found(&mut w, &seller, Gear::Ring);
    w.list(&seller, &mint, PRICE).unwrap();
    (w, seller, buyer, mint)
}

/// How many of a ticket a wallet holds, and who else may move it.
fn held(w: &World, wallet: &Pubkey, mint: &Pubkey) -> (u64, Option<Pubkey>) {
    let account = w
        .svm
        .get_account_for(Base, &ticket_address(wallet, mint))
        .unwrap();
    let token = StateWithExtensions::<TokenAccount>::unpack(&account.data)
        .unwrap()
        .base;
    (token.amount, token.delegate.into())
}

fn is_listed(w: &World, mint: &Pubkey, seller: &Pubkey) -> bool {
    let listing = w.svm.get_account_for(Base, &listing_address(mint, seller));
    listing.is_some_and(|account| !account.data.is_empty())
}

#[test]
fn a_listed_ticket_stays_in_the_sellers_wallet() {
    let (w, seller, _, mint) = listed();
    let listing = listing_address(&mint, &seller.pubkey());
    assert_eq!(held(&w, &seller.pubkey(), &mint), (1, Some(listing)));

    let written: Listing = w.read(Base, &listing);
    assert_eq!(
        (written.seller, written.mint, written.gear, written.price),
        (seller.pubkey(), mint, Gear::Ring, PRICE)
    );
}

#[test]
fn a_sale_burns_the_fee_and_pays_the_seller_the_rest() {
    let (mut w, seller, buyer, mint) = listed();
    let (had, supply) = (w.pocket(&seller.pubkey()), w.supply());
    w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .unwrap();
    assert!(w.last_cost < 200_000, "{} units", w.last_cost);

    let fee = PRICE * EXCHANGE_FEE_PERCENT / 100;
    assert_eq!(w.pocket(&buyer.pubkey()), POCKET - PRICE);
    assert_eq!(w.pocket(&seller.pubkey()), had + PRICE - fee);
    // POCKET came out of thin air with the buyer's first purse.
    assert_eq!(w.supply(), supply + POCKET - fee);

    // The ticket is the buyer's alone, and the listing is gone.
    assert_eq!(held(&w, &buyer.pubkey(), &mint), (1, None));
    assert_eq!(held(&w, &seller.pubkey(), &mint), (0, None));
    assert!(!is_listed(&w, &mint, &seller.pubkey()));
}

#[test]
fn the_exchange_remembers_its_sales() {
    let (mut w, seller, buyer, mint) = listed();
    w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .unwrap();
    // Sold on for more.
    w.list(&buyer, &mint, 2 * PRICE).unwrap();
    w.buy_ticket(&seller, &buyer.pubkey(), &mint, 2 * PRICE)
        .unwrap();

    let exchange: Exchange = w.read(Base, &exchange_address());
    assert_eq!(exchange.sold, 2);
    assert_eq!(exchange.last_price[Gear::Ring as usize], 2 * PRICE);
    let sales = exchange.sales[..2].iter();
    assert_eq!(
        sales
            .map(|sale| (sale.gear, sale.price, sale.buyer))
            .collect::<Vec<_>>(),
        [
            (Gear::Ring, PRICE, buyer.pubkey()),
            (Gear::Ring, 2 * PRICE, seller.pubkey())
        ]
    );
}

#[test]
fn nobody_pays_more_than_the_price_they_saw() {
    let (mut w, seller, buyer, mint) = listed();
    w.cancel(&seller, &mint).unwrap();
    w.list(&seller, &mint, 2 * PRICE).unwrap();
    let dearer = w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE);
    fails_with(dearer, "PriceChanged");
}

#[test]
fn a_seller_takes_a_listing_down_again() {
    let (mut w, seller, buyer, mint) = listed();
    w.cancel(&seller, &mint).unwrap();
    assert_eq!(held(&w, &seller.pubkey(), &mint), (1, None));
    assert!(!is_listed(&w, &mint, &seller.pubkey()));
    assert!(w
        .buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .is_err());

    // Only the seller does.
    w.list(&seller, &mint, PRICE).unwrap();
    assert!(w.cancel(&buyer, &mint).is_err());
}

#[test]
fn a_listing_needs_a_price_and_a_ticket_of_the_sellers() {
    let mut w = World::new();
    let [seller, other] = humans();
    let mint = found(&mut w, &seller, Gear::Hound);
    fails_with(w.list(&seller, &mint, 0), "NoPrice");
    assert!(w.list(&other, &mint, PRICE).is_err());
}

#[test]
fn a_ticket_that_has_left_the_wallet_is_not_sold() {
    let (mut w, seller, buyer, mint) = listed();
    let elsewhere = Keypair::new().pubkey();
    w.hand_over(&mint, &seller.pubkey(), &elsewhere);
    assert!(w
        .buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .is_err());
    assert_eq!(w.pocket(&buyer.pubkey()), POCKET);
}

#[test]
fn a_buyer_who_cannot_pay_gets_nothing() {
    let (mut w, seller, buyer, mint) = listed();
    w.cancel(&seller, &mint).unwrap();
    w.list(&seller, &mint, 2 * POCKET).unwrap();
    assert!(w
        .buy_ticket(&buyer, &seller.pubkey(), &mint, 2 * POCKET)
        .is_err());
    assert_eq!(held(&w, &seller.pubkey(), &mint).0, 1);
}

#[test]
fn a_listed_ticket_stays_out_of_its_sellers_runs() {
    let (mut w, seller, _, mint) = listed();
    w.shown = vec![mint];
    let worn = w.create(&seller, RoomSize::Solo, PURSE).map(|_| ());
    fails_with(worn, "OnOffer");

    // Taken down, it is worn again.
    w.cancel(&seller, &mint).unwrap();
    w.shown = vec![mint];
    let run = w.play(RoomSize::Solo, &[seller.insecure_clone()]);
    assert_eq!(w.player(run, &seller).worn[0], Gear::Ring);
}

#[test]
fn a_ticket_worn_in_a_run_is_sold_once_its_hero_is_home() {
    let mut w = World::new();
    let [seller, buyer] = humans();
    let mint = found(&mut w, &seller, Gear::Ring);
    w.shown = vec![mint];
    let run = w.play(RoomSize::Solo, &[seller.insecure_clone()]);
    w.shown = vec![];
    w.list(&seller, &mint, PRICE).unwrap();
    let early = w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE);
    fails_with(early, "WornElsewhere");

    w.spirit_away(run, &seller);
    w.run_out(run);
    w.bring_home(run, &[seller.pubkey()]);
    w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .unwrap();

    // And the buyer wears it into a run of their own.
    w.shown = vec![mint];
    let run = w.play(RoomSize::Solo, &[buyer.insecure_clone()]);
    assert_eq!(
        w.player(run, &buyer).worn,
        [Gear::Ring, Gear::None, Gear::None]
    );
}

/// Writes what is left in an arm, as its runs would have.
fn wear_down(w: &mut World, mint: &Pubkey, left: u16) {
    let address = charges_address(mint);
    let mut account = w.svm.get_account_for(Base, &address).unwrap();
    Charges { left }
        .try_serialize(&mut account.data.as_mut_slice())
        .unwrap();
    w.svm.set_account(address, account).unwrap();
}

#[test]
fn an_arm_is_bought_with_what_the_buyer_saw_left_in_it() {
    let mut w = World::new();
    let [seller, buyer] = humans();
    let mint = found(&mut w, &seller, Gear::Pike);
    w.list(&seller, &mint, PRICE).unwrap();

    // The seller wears it down behind the listing's back.
    wear_down(&mut w, &mint, PIKE_CHARGES - PIKE_A_RUN as u16);
    let stale = w.buy_ticket_seen(&buyer, &seller.pubkey(), &mint, PRICE, PIKE_CHARGES);
    fails_with(stale, "NotAsShown");
    assert_eq!(w.pocket(&buyer.pubkey()), POCKET);

    w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .unwrap();
    assert_eq!(held(&w, &buyer.pubkey(), &mint), (1, None));
}

#[test]
fn an_arm_with_nothing_left_in_it_is_neither_offered_nor_bought() {
    let mut w = World::new();
    let [seller, buyer] = humans();
    let mint = found(&mut w, &seller, Gear::Pike);
    w.list(&seller, &mint, PRICE).unwrap();
    wear_down(&mut w, &mint, 0);
    let empty = w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE);
    fails_with(empty, "Spent");

    w.cancel(&seller, &mint).unwrap();
    fails_with(w.list(&seller, &mint, PRICE), "Spent");
}

#[test]
fn the_merchant_pays_for_the_iron_of_a_spent_arm_and_the_ticket_is_gone() {
    let mut w = World::new();
    let seller = Keypair::new();
    let mint = found(&mut w, &seller, Gear::Pike);
    fails_with(w.scrap(&seller, &mint), "NotSpent");

    wear_down(&mut w, &mint, 0);
    let (had, vault) = (w.pocket(&seller.pubkey()), w.heller(&vault_address()));
    w.scrap(&seller, &mint).unwrap();
    assert_eq!(w.pocket(&seller.pubkey()), had + SCRAP_PRICE);
    assert_eq!(w.heller(&vault_address()), vault - SCRAP_PRICE);
    assert_eq!(held(&w, &seller.pubkey(), &mint).0, 0);

    // There is no second price for it, and none for what is no arm.
    assert!(w.scrap(&seller, &mint).is_err());
    let ring = found(&mut w, &seller, Gear::Ring);
    fails_with(w.scrap(&seller, &ring), "NotSpent");
}

#[test]
fn an_arm_from_before_the_count_was_kept_is_spent_and_scrapped() {
    let mut w = World::new();
    let seller = Keypair::new();
    let mint = found(&mut w, &seller, Gear::Hammer);
    // Its record was never written: nobody owns the address.
    let mut record = w
        .svm
        .get_account_for(Base, &charges_address(&mint))
        .unwrap();
    (record.owner, record.data) = (Pubkey::default(), Vec::new());
    w.svm.set_account(charges_address(&mint), record).unwrap();

    fails_with(w.list(&seller, &mint, PRICE), "Spent");
    let had = w.pocket(&seller.pubkey());
    w.scrap(&seller, &mint).unwrap();
    assert_eq!(w.pocket(&seller.pubkey()), had + SCRAP_PRICE);
}

#[test]
fn an_arm_whose_last_charges_are_down_in_a_run_is_not_scrapped() {
    let mut w = World::new();
    let seller = Keypair::new();
    let mint = found(&mut w, &seller, Gear::Pike);
    wear_down(&mut w, &mint, PIKE_A_RUN as u16);
    w.shown = vec![mint];
    let run = w.play(RoomSize::Solo, &[seller.insecure_clone()]);
    assert_eq!(w.charges(&mint), 0);
    fails_with(w.scrap(&seller, &mint), "WornElsewhere");

    w.spirit_away(run, &seller);
    w.run_out(run);
    w.bring_home(run, &[seller.pubkey()]);
    w.scrap(&seller, &mint).unwrap();
}

#[test]
fn a_listing_comes_down_even_without_the_tickets_account() {
    let (mut w, seller, buyer, mint) = listed();
    let team = w.team.pubkey();
    let rent = w.balance(&team);
    w.cancel_without_ticket(&seller, &mint).unwrap();
    assert!(!is_listed(&w, &mint, &seller.pubkey()));
    assert!(w.balance(&team) > rent);
    assert!(w
        .buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .is_err());
}
