mod common;

use {
    anchor_spl::token_interface::spl_token_2022::{
        extension::StateWithExtensions, state::Account as TokenAccount,
    },
    common::*,
    pawnished::{accounts, instruction as ix, Exchange, Listing, EXCHANGE_FEE_PERCENT, HELLER},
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
fn a_ticket_worn_in_a_run_is_sold_once_its_hero_is_home() {
    let (mut w, seller, buyer, mint) = listed();
    w.shown = vec![mint];
    let run = w.play(RoomSize::Solo, &[seller.insecure_clone()]);
    w.shown = vec![];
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

#[test]
fn a_record_from_before_the_arms_grows_and_keeps_its_sales() {
    let (mut w, seller, buyer, mint) = listed();
    w.buy_ticket(&buyer, &seller.pubkey(), &mint, PRICE)
        .unwrap();

    // As it was when there were eight kinds of ticket.
    let address = exchange_address();
    let mut account = w.svm.get_account_for(Base, &address).unwrap();
    let whole = account.data.len();
    account.data.truncate(whole - (Gear::ROOM - 8) * 8);
    w.svm.set_account(address, account).unwrap();

    let team = w.team.insecure_clone();
    let grow = accounts::GrowExchange {
        payer: team.pubkey(),
        exchange: address,
        system_program: anchor_lang::solana_program::system_program::ID,
    };
    w.send(grow, ix::GrowExchange {}, &team).unwrap();
    let exchange: Exchange = w.read(Base, &address);
    assert_eq!(exchange.sold, 1);
    assert_eq!(exchange.last_price[Gear::Ring as usize], PRICE);
    assert_eq!(exchange.last_price[Gear::Pike as usize], 0);

    // And a second call changes nothing.
    let grow = accounts::GrowExchange {
        payer: team.pubkey(),
        exchange: address,
        system_program: anchor_lang::solana_program::system_program::ID,
    };
    w.send(grow, ix::GrowExchange {}, &team).unwrap();
    assert_eq!(w.read::<Exchange>(Base, &address).sold, 1);
}
