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
        RING_PERCENT, SLIME_DROP_PERCENT, SLIME_SIGHT,
    },
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;
/// Where `line_up` puts a chest on the squad map, and the floor below it.
const BESIDE: (u8, u8) = (1, 2);

/// A wallet that found this in a run, carried it out and has its pawn
/// ticket. Returns what it shows at the door to wear it.
fn found(w: &mut World, host: &Keypair, gear: Gear) -> Worn {
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_player(run, host, |player| player.find = gear);
    w.spirit_away(run, host);
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    w.mint_ticket(&host.pubkey()).unwrap();
    Worn {
        gear,
        run,
        finder: host.pubkey(),
    }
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
    w.set_monsters(run, |monsters| monsters.find = Gear::Ferret);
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
    w.set_monsters(run, |monsters| monsters.find = Gear::Ring);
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
fn a_found_ring_gets_a_ticket_of_its_own() {
    let mut w = World::new();
    let host = Keypair::new();
    let shown = found(&mut w, &host, Gear::Ring);
    let (mint, _) = ticket_mint(Gear::Ring, &shown.run, &host.pubkey());
    let account = w.svm.get_account_for(Base, &mint).unwrap();
    let state = StateWithExtensions::<Mint>::unpack(&account.data).unwrap();
    let written = state.get_variable_len_extension::<TokenMetadata>().unwrap();
    assert_eq!(written.name, Gear::Ring.name());
    assert_eq!(state.base.supply, 1);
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

#[test]
fn nobody_wears_what_they_hold_no_ticket_for() {
    let mut w = World::new();
    let [owner, other] = humans();
    let shown = found(&mut w, &owner, Gear::Ring);

    // Another wallet names the owner's ticket and the owner's token account.
    let (mint, _) = ticket_mint(Gear::Ring, &shown.run, &owner.pubkey());
    let run = run_address(&other.pubkey(), 1);
    let wallet_heller = w.put_heller_account(&other.pubkey());
    w.fund(&wallet_heller, POCKET);
    let mut create = instruction(
        accounts::CreateRun {
            payer: w.team.pubkey(),
            wallet: other.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &other.pubkey()),
            contract: contract_address(&other.pubkey(), Hero::Garrick),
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
            region: Region::Europe,
            purse: PURSE,
            hero: Hero::Garrick,
            session: other.pubkey(),
            worn: vec![shown],
        },
    );
    let theirs = ticket_address(&owner.pubkey(), &mint);
    create
        .accounts
        .push(AccountMeta::new_readonly(theirs, false));
    let team = w.team.insecure_clone();
    fails_with(w.send_to(Base, create, &[&team, &other]), "NotYours");
}

#[test]
fn a_ticket_for_another_thing_is_no_ring_and_a_hammer_is_not_worn() {
    let mut w = World::new();
    let host = Keypair::new();
    let hound = found(&mut w, &host, Gear::Hound);
    // The hound's ticket, shown as a ring's.
    w.shown = vec![Worn {
        gear: Gear::Ring,
        ..hound
    }];
    fails_with(
        w.create(&host, RoomSize::Solo, PURSE).map(|_| ()),
        "NotYours",
    );

    let mut w = World::new();
    let host = Keypair::new();
    w.shown = vec![found(&mut w, &host, Gear::Hammer)];
    fails_with(
        w.create(&host, RoomSize::Solo, PURSE).map(|_| ()),
        "NotYours",
    );
}
