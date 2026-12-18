mod common;

use {
    anchor_lang::prelude::AccountMeta,
    anchor_spl::token_interface::{
        spl_token_2022::extension::{BaseStateWithExtensions, StateWithExtensions},
        spl_token_2022::state::Mint,
        spl_token_metadata_interface::state::TokenMetadata,
    },
    common::*,
    pawnished::{
        accounts, dice::Dice, instruction as ix, CALM_TICKS, FIND_PERCENT, GLOW_TILES,
        RING_PERCENT, SLIME_DROP_PERCENT, SLIME_SIGHT, STUB_HOLD_SLOTS,
    },
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;
/// Where `line_up` puts a chest on the squad map, and the floor below it.
const BESIDE: (u8, u8) = (1, 2);

/// A wallet that found this in a run, carried it out and has its pawn
/// ticket. Returns the ticket's mint, which it shows at the door to wear it.
fn found(w: &mut World, host: &Keypair, gear: Gear) -> Pubkey {
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_player(run, host, |player| player.find = gear);
    w.spirit_away(run, host);
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    w.mint_ticket(&host.pubkey()).unwrap()
}

/// One hero alone on the squad map who wears this.
fn wearing(gear: Gear) -> (World, Keypair, Pubkey) {
    let mut w = World::new();
    let host = Keypair::new();
    w.shown = vec![found(&mut w, &host, gear)];
    let run = w.play(RoomSize::Squad, &[host.insecure_clone()]);
    (w, host, run)
}

#[test]
fn the_draw_puts_something_to_wear_in_one_opening_of_some_runs() {
    let (w, _, run) = alone();
    let state: Run = w.read(Ephemeral, &run);
    let mut monsters = w.monsters(run);
    let mut runs_with_a_find = 0u64;
    for seed in 0..200u8 {
        monsters.find = Gear::None;
        monsters.place(&state, &mut Dice::new(&[seed; 32]));
        if monsters.find != Gear::None {
            assert!(Gear::FOUND.contains(&monsters.find));
            let chests = monsters.chests.iter().filter(|chest| chest.x != 0).count();
            assert!((monsters.opened_before as usize) < chests);
            runs_with_a_find += 1;
        }
    }
    assert!(runs_with_a_find.abs_diff(2 * FIND_PERCENT) < 20);
}

#[test]
fn what_a_chest_holds_goes_to_whoever_opens_it() {
    let (mut w, host, run) = alone();
    w.set_monsters(run, |monsters| {
        monsters.find = Gear::Ferret;
        monsters.opened_before = 0;
    });
    walk_to(&mut w, run, &host, BESIDE);
    let number = ready(&mut w, run, &host);
    w.open_chest(run, &host, number).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::None);
    w.wait_slots(pawnished::CHEST_SLOTS);
    w.loot_chest(run, &host).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::Ferret);
    assert_eq!(w.monsters(run).find, Gear::None);
}

#[test]
fn it_waits_for_the_opening_the_draw_named() {
    let (mut w, host, run) = alone();
    w.set_monsters(run, |monsters| {
        monsters.find = Gear::Ring;
        monsters.opened_before = 1;
    });
    walk_to(&mut w, run, &host, BESIDE);
    let number = ready(&mut w, run, &host);
    w.open_chest(run, &host, number).unwrap();
    w.wait_slots(pawnished::CHEST_SLOTS);
    w.loot_chest(run, &host).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::None);
    let monsters = w.monsters(run);
    assert_eq!((monsters.find, monsters.opened_before), (Gear::Ring, 0));
}

#[test]
fn a_hero_with_the_hammer_leaves_it_for_the_next_opening() {
    let (mut w, host, run) = alone();
    w.set_monsters(run, |monsters| {
        monsters.find = Gear::Ring;
        monsters.opened_before = 0;
    });
    w.set_player(run, &host, |player| player.find = Gear::Hammer);
    walk_to(&mut w, run, &host, BESIDE);
    let number = ready(&mut w, run, &host);
    w.open_chest(run, &host, number).unwrap();
    w.wait_slots(pawnished::CHEST_SLOTS);
    w.loot_chest(run, &host).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::Hammer);
    let monsters = w.monsters(run);
    assert_eq!((monsters.find, monsters.opened_before), (Gear::Ring, 0));
}

#[test]
fn a_found_ring_gets_a_ticket_of_its_own_and_a_stub() {
    let mut w = World::new();
    let host = Keypair::new();
    let mint = found(&mut w, &host, Gear::Ring);
    let account = w.svm.get_account_for(Base, &mint).unwrap();
    let state = StateWithExtensions::<Mint>::unpack(&account.data).unwrap();
    let written = state.get_variable_len_extension::<TokenMetadata>().unwrap();
    assert_eq!(written.name, Gear::Ring.name());
    assert_eq!(state.base.supply, 1);

    let stub: Stub = w.read(Base, &stub_address(&mint));
    assert_eq!((stub.mint, stub.gear), (mint, Gear::Ring));
    assert_eq!(stub.wearer, Pubkey::default());
}

#[test]
fn a_hero_wears_what_their_wallet_holds_a_ticket_for() {
    let (w, host, run) = wearing(Gear::Ring);
    assert_eq!(w.player(run, &host).worn, [Gear::Ring, Gear::None]);

    let (w, host, run) = wearing(Gear::Hound);
    assert_eq!(w.player(run, &host).worn, [Gear::None, Gear::Hound]);
}

#[test]
fn the_ring_of_greed_makes_a_kill_leave_more() {
    let (mut w, host, run) = wearing(Gear::Ring);
    hunt(&mut w, run, &host, NEAR);
    assert_eq!(w.monsters(run).list[NEAR].health, 0);
    assert_eq!(w.player(run, &host).dust, DROP * (100 + RING_PERCENT) / 100);
}

#[test]
fn the_ring_is_noticed_from_further_off_and_the_purse_from_closer() {
    let glow = GLOW_TILES as u8;
    for (gear, gap, noticed) in [
        (Gear::Ring, SLIME_SIGHT + glow, true),
        (Gear::Ring, SLIME_SIGHT + glow + 1, false),
        (Gear::Purse, SLIME_SIGHT - glow, true),
        (Gear::Purse, SLIME_SIGHT - glow + 1, false),
    ] {
        let (mut w, host, run) = wearing(gear);
        let (x, y) = slime(&w, run, NEAR);
        // One row above the slime, so it has to come closer to pounce.
        w.place(run, &host, (x + gap - 1, y - 1));
        w.ticks(run, CALM_TICKS + 2);
        assert_eq!(slime(&w, run, NEAR) != (x, y), noticed, "{gear:?} at {gap}");
    }
}

/// Opens a solo room for a wallet that shows these accounts for a ticket.
fn open_showing(w: &mut World, host: &Keypair, shown: [AccountMeta; 3]) -> Result<(), String> {
    let run = run_address(&host.pubkey(), 1);
    let wallet_heller = w.put_heller_account(&host.pubkey());
    w.fund(&wallet_heller, POCKET);
    let mut create = instruction(
        accounts::CreateRun {
            payer: w.team.pubkey(),
            wallet: host.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
            contract: contract_address(&host.pubkey(), Hero::Garrick),
            bank: bank_address(),
            mint: w.mint,
            escrow: escrow_address(&run),
            wallet_heller,
            token_program: anchor_spl::token::ID,
            system_program: anchor_lang::solana_program::system_program::ID,
        },
        ix::CreateRun {
            run_id: 1,
            room: RoomSize::Solo,
            dungeon: Dungeon::OldMint,
            region: Region::Europe,
            purse: PURSE,
            hero: Hero::Garrick,
            session: host.pubkey(),
        },
    );
    create.accounts.extend(shown);
    let team = w.team.insecure_clone();
    w.send_to(Base, create, &[&team, host])
}

#[test]
fn nobody_wears_what_they_hold_no_ticket_for() {
    let mut w = World::new();
    let [owner, other] = humans();
    let mint = found(&mut w, &owner, Gear::Ring);

    // Another wallet shows the owner's token account.
    let theirs = w.showing(&owner.pubkey(), &mint);
    fails_with(open_showing(&mut w, &other, theirs), "NotYours");
}

#[test]
fn a_token_without_a_stub_is_no_ticket_and_a_hammer_is_not_worn() {
    let mut w = World::new();
    let [host, other] = humans();
    let ring = found(&mut w, &host, Gear::Ring);
    let hammer = found(&mut w, &other, Gear::Hammer);

    // The ring's token account with the stub of another ticket.
    let mut shown = w.showing(&host.pubkey(), &ring);
    shown[1] = AccountMeta::new(stub_address(&hammer), false);
    fails_with(open_showing(&mut w, &host, shown.clone()), "NotYours");
    // And with an account that is no stub at all.
    shown[1] = AccountMeta::new(contract_address(&host.pubkey(), Hero::Garrick), false);
    fails_with(open_showing(&mut w, &host, shown), "NotYours");

    w.shown = vec![hammer];
    fails_with(
        w.create(&other, RoomSize::Solo, PURSE).map(|_| ()),
        "NotYours",
    );
}

#[test]
fn a_ticket_is_worn_by_one_hero_at_a_time() {
    let mut w = World::new();
    let [owner, buyer] = humans();
    let mint = found(&mut w, &owner, Gear::Ring);
    w.shown = vec![mint];
    let run = w.play(RoomSize::Solo, &[owner.insecure_clone()]);
    let wearer = player_address(&run, &owner.pubkey());
    assert_eq!(w.read::<Stub>(Base, &stub_address(&mint)).wearer, wearer);

    // Sold while its hero is still down there.
    w.hand_over(&mint, &owner.pubkey(), &buyer.pubkey());
    let shown = w.showing(&buyer.pubkey(), &mint);
    fails_with(open_showing(&mut w, &buyer, shown.clone()), "WornElsewhere");
    // Naming someone else as its last wearer does not help.
    let mut lied = shown.clone();
    lied[2] = AccountMeta::new_readonly(Pubkey::new_unique(), false);
    fails_with(open_showing(&mut w, &buyer, lied), "WornElsewhere");

    // Once that run is paid out, the buyer wears it.
    w.spirit_away(run, &owner);
    w.run_out(run);
    w.bring_home(run, &[owner.pubkey()]);
    open_showing(&mut w, &buyer, shown).unwrap();
    let theirs = player_address(&run_address(&buyer.pubkey(), 1), &buyer.pubkey());
    assert_eq!(w.read::<Stub>(Base, &stub_address(&mint)).wearer, theirs);
}

#[test]
fn its_hero_wears_it_run_after_run() {
    let mut w = World::new();
    let host = Keypair::new();
    let mint = found(&mut w, &host, Gear::Purse);
    for _ in 0..2 {
        w.shown = vec![mint];
        let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
        assert_eq!(w.player(run, &host).worn, [Gear::Purse, Gear::None]);
        w.spirit_away(run, &host);
        w.run_out(run);
        w.bring_home(run, &[host.pubkey()]);
    }
}

#[test]
fn a_run_that_never_comes_home_holds_a_ticket_for_a_day() {
    let mut w = World::new();
    let [owner, buyer] = humans();
    let mint = found(&mut w, &owner, Gear::Hound);
    w.shown = vec![mint];
    w.play(RoomSize::Solo, &[owner.insecure_clone()]);
    w.hand_over(&mint, &owner.pubkey(), &buyer.pubkey());
    let shown = w.showing(&buyer.pubkey(), &mint);

    let worn_at = w.read::<Stub>(Base, &stub_address(&mint)).worn_at_slot;
    w.wait_slots(worn_at + STUB_HOLD_SLOTS - w.slot());
    fails_with(open_showing(&mut w, &buyer, shown.clone()), "WornElsewhere");
    w.wait_slots(1);
    open_showing(&mut w, &buyer, shown).unwrap();
}
