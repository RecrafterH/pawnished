mod common;

use {
    common::*,
    pawnished::{
        BAG_MOST, MAX_POTIONS, POTION_HEAL, TOWN_POTION_PRICE, TOWN_WARE_PRICE, WARE_CARRY,
    },
    Potion::{Haste, Healing},
};

const FLASK: usize = Ware::Flask as usize;
const WRIT: usize = Ware::Writ as usize;

/// A wallet that has been to the Merchant in town.
fn shopper(potions: [u8; 3], wares: [u8; 4]) -> (World, Keypair) {
    let mut w = World::new();
    let host = Keypair::new();
    w.stock_up(&host, potions, wares).unwrap();
    (w, host)
}

#[test]
fn the_merchant_in_town_fills_the_bag_for_heller() {
    let mut w = World::new();
    let host = Keypair::new();
    let vault = w.heller(&vault_address());
    w.stock_up(&host, [2, 0, 1], [1, 0, 1, 0]).unwrap();

    let price = 3 * TOWN_POTION_PRICE + TOWN_WARE_PRICE[FLASK] + TOWN_WARE_PRICE[WRIT];
    assert_eq!(w.pocket(&host.pubkey()), POCKET - price);
    assert_eq!(w.heller(&vault_address()), vault + price);
    let bag = w.bag(&host.pubkey());
    assert_eq!(
        (bag.wallet, bag.potions, bag.wares),
        (host.pubkey(), [2, 0, 1], [1, 0, 1, 0])
    );

    // A second visit adds to what is there.
    w.stock_up(&host, [1, 1, 0], [0; 4]).unwrap();
    assert_eq!(w.bag(&host.pubkey()).potions, [3, 1, 1]);
}

#[test]
fn nothing_is_not_a_purchase_and_a_bag_only_holds_so_much() {
    let (mut w, host) = shopper([BAG_MOST, 0, 0], [0; 4]);
    fails_with(w.stock_up(&host, [0; 3], [0; 4]), "NothingBought");
    fails_with(w.stock_up(&host, [1, 0, 0], [0; 4]), "BagFull");
    fails_with(w.stock_up(&host, [0; 3], [0, u8::MAX, 0, 0]), "BagFull");
    assert_eq!(w.bag(&host.pubkey()).potions, [BAG_MOST, 0, 0]);
}

#[test]
fn nobody_buys_with_heller_they_do_not_have() {
    let mut w = World::new();
    let host = Keypair::new();
    // Eighteen potions leave less in a pocket than nine writs cost.
    w.stock_up(&host, [9, 9, 0], [0; 4]).unwrap();
    assert!(w.pocket(&host.pubkey()) < 9 * TOWN_WARE_PRICE[WRIT]);
    assert!(w.stock_up(&host, [0; 3], [0, 0, 9, 0]).is_err());
    assert_eq!(w.bag(&host.pubkey()).wares, [0; 4]);
}

#[test]
fn a_hero_takes_down_what_they_may_carry_and_the_rest_stays() {
    let (mut w, host) = shopper([4, 1, 0], [3, 0, 1, 1]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);

    let player = w.player(run, &host);
    assert_eq!(player.bottles, [MAX_POTIONS, 1, 0]);
    assert_eq!(player.wares, [WARE_CARRY[FLASK], 0, 1, 1]);
    assert_eq!(player.packed, player.wares);
    let bag = w.bag(&host.pubkey());
    assert_eq!(bag.potions, [4 - MAX_POTIONS, 0, 0]);
    assert_eq!(bag.wares, [3 - WARE_CARRY[FLASK], 0, 0, 0]);
    // A writ from town is in force from the first step.
    assert!(w.monsters(run).writs[0]);
}

#[test]
fn a_bottle_is_drunk_where_there_are_no_fragments() {
    let (mut w, host) = shopper([1, 0, 0], [0; 4]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| monsters.damage[0] = 35);

    w.brew(run, &host, Healing).unwrap();
    let player = w.player(run, &host);
    assert_eq!((player.bottles, player.potions), ([0; 3], [1, 0, 0]));
    assert_eq!(w.monsters(run).damage[0], 35 - POTION_HEAL);
    // The one bottle is gone, and nothing was brought of the other kind.
    fails_with(w.brew(run, &host, Healing), "NoFragments");
    fails_with(w.brew(run, &host, Haste), "NoFragments");
}

#[test]
fn fragments_are_used_before_a_bottle() {
    let (mut w, host) = shopper([1, 0, 0], [0; 4]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| monsters.damage[0] = 35);
    w.set_player(run, &host, |player| player.fragments = [9; 3]);

    w.brew(run, &host, Healing).unwrap();
    assert_eq!(w.player(run, &host).bottles, [1, 0, 0]);
}

#[test]
fn bottles_count_toward_what_a_hero_may_drink() {
    let (mut w, host) = shopper([MAX_POTIONS, 0, 0], [0; 4]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_player(run, &host, |player| player.fragments = [9; 3]);
    for _ in 0..MAX_POTIONS {
        w.set_monsters(run, |monsters| monsters.damage[0] = 35);
        w.brew(run, &host, Healing).unwrap();
    }
    w.set_monsters(run, |monsters| monsters.damage[0] = 35);
    fails_with(w.brew(run, &host, Healing), "NoMorePotions");
}

#[test]
fn what_comes_out_through_the_gate_unused_goes_back_into_the_bag() {
    let (mut w, host) = shopper([2, 1, 0], [2, 1, 1, 1]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| monsters.damage[0] = 35);
    w.brew(run, &host, Healing).unwrap();
    // One flask thrown, and one bought from the Merchant below on top:
    // only what was brought from town goes back.
    w.set_player(run, &host, |player| player.wares[FLASK] = 2);
    w.spirit_away(run, &host);
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);

    let bag = w.bag(&host.pubkey());
    assert_eq!(bag.potions, [1, 1, 0]);
    // The writ was never needed. The Tollkeeper's token was used at the gate.
    assert_eq!(bag.wares, [2, 1, 1, 0]);
}

#[test]
fn a_writ_that_saved_its_hero_does_not_come_back() {
    let (mut w, host) = shopper([0; 3], [0, 0, 1, 0]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| monsters.writs[0] = false);
    w.spirit_away(run, &host);
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    assert_eq!(w.bag(&host.pubkey()).wares, [0; 4]);
}

#[test]
fn whoever_stays_below_loses_what_they_brought() {
    let (mut w, host) = shopper([2, 0, 0], [1, 0, 0, 0]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    let bag = w.bag(&host.pubkey());
    assert_eq!((bag.potions, bag.wares), ([0; 3], [0; 4]));
}

#[test]
fn leaving_the_lobby_puts_everything_back() {
    let (mut w, host) = shopper([2, 1, 0], [1, 0, 1, 1]);
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    assert_eq!(w.bag(&host.pubkey()).potions, [0; 3]);
    let team = w.team.pubkey();
    w.leave(run, &host, team).unwrap();
    let bag = w.bag(&host.pubkey());
    assert_eq!((bag.potions, bag.wares), ([2, 1, 0], [1, 0, 1, 1]));
}

#[test]
fn a_guest_packs_from_their_own_bag() {
    let (mut w, guest) = shopper([1, 0, 0], [0; 4]);
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    assert_eq!(w.player(run, &guest).bottles, [1, 0, 0]);
    assert_eq!(w.player(run, &host).bottles, [0; 3]);
}

#[test]
fn nobody_packs_from_or_returns_to_another_wallets_bag() {
    let (mut w, rich) = shopper([2, 0, 0], [0; 4]);
    let poor = Keypair::new();
    // The bag is found by the wallet that sits down: another one's is refused.
    let run = run_address(&poor.pubkey(), 1);
    let wallet_heller = w.put_heller_account(&poor.pubkey());
    w.fund(&wallet_heller, POCKET);
    let stolen = w.send(
        pawnished::accounts::CreateRun {
            payer: w.team.pubkey(),
            wallet: poor.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &poor.pubkey()),
            contract: contract_address(&poor.pubkey(), Hero::Garrick),
            record: record_address(&poor.pubkey()),
            bank: bank_address(),
            mint: w.mint,
            escrow: escrow_address(&run),
            wallet_heller,
            bag: bag_address(&rich.pubkey()),
            token_program: anchor_spl::token::ID,
            system_program: anchor_lang::system_program::ID,
        },
        pawnished::instruction::CreateRun {
            run_id: 1,
            room: RoomSize::Solo,
            dungeon: Dungeon::OldMint,
            region: Region::Europe,
            purse: PURSE,
            hero: Hero::Garrick,
            session: poor.pubkey(),
        },
        &poor,
    );
    fails_with(stolen, "ConstraintSeeds");
    assert_eq!(w.bag(&rich.pubkey()).potions, [2, 0, 0]);
}

#[test]
fn what_a_hero_brings_back_goes_into_no_bag_but_their_own() {
    let (mut w, host) = shopper([1, 0, 0], [0; 4]);
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.spirit_away(run, &host);
    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();
    let team = w.team.pubkey();
    let other = Keypair::new();
    w.stock_up(&other, [0, 1, 0], [0; 4]).unwrap();
    let theirs = pawnished::accounts::ClosePlayer {
        bag: bag_address(&other.pubkey()),
        ..w.closing(run, &host.pubkey(), team)
    };
    fails_with(w.close_with(theirs), "ConstraintSeeds");
    w.close(run, &host.pubkey(), team).unwrap();
    assert_eq!(w.bag(&host.pubkey()).potions, [1, 0, 0]);
}
