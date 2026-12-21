mod common;

use {
    anchor_spl::token_interface::{
        spl_token_2022::{
            extension::{BaseStateWithExtensions, StateWithExtensions},
            state::{Account as TokenAccount, Mint},
        },
        spl_token_metadata_interface::state::TokenMetadata,
    },
    common::*,
    pawnished::{accounts, Kind, Monster, CALM_TICKS, MASTER, TICKET_SYMBOL},
    solana_account::Account,
    Direction::Left,
};

/// A solo run that has been paid out, whose host struck the Mintmaster
/// down and, if `out`, left through the gate with his hammer.
fn with_the_hammer(out: bool) -> (World, Keypair, Pubkey) {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_player(run, &host, |player| player.find = Gear::Hammer);
    if out {
        w.spirit_away(run, &host);
    }
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    (w, host, run)
}

fn on_solana(w: &World, address: &Pubkey) -> Account {
    w.svm.get_account_for(Base, address).unwrap()
}

#[test]
fn the_blow_that_fells_the_mintmaster_leaves_his_hammer() {
    let (mut w, host, run) = alone();
    w.ticks(run, CALM_TICKS);
    let press = first_map(RoomSize::Squad).press();
    w.place(run, &host, (press.0 + 1, press.1));
    w.set_monsters(run, |monsters| {
        monsters.list[MASTER] = Monster {
            kind: Kind::Mintmaster,
            x: press.0,
            y: press.1,
            health: 2,
            ..Default::default()
        };
    });

    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::None);
    w.wait_slots(Hero::Garrick.swing_slots());
    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(w.player(run, &host).find, Gear::Hammer);
}

#[test]
fn whoever_carries_it_out_gets_its_pawn_ticket() {
    let (mut w, host, run) = with_the_hammer(true);
    let mint = w.mint_ticket(&host.pubkey()).unwrap();
    assert!(w.last_cost < 200_000);

    let held = on_solana(&w, &ticket_address(&host.pubkey(), &mint));
    let held = StateWithExtensions::<TokenAccount>::unpack(&held.data).unwrap();
    assert_eq!((held.base.amount, held.base.owner), (1, host.pubkey()));

    // There is one of it, for good.
    let account = on_solana(&w, &mint);
    let state = StateWithExtensions::<Mint>::unpack(&account.data).unwrap();
    assert_eq!((state.base.supply, state.base.decimals), (1, 0));
    assert!(state.base.mint_authority.is_none() && state.base.freeze_authority.is_none());

    // It says what it is and where it was found, and nobody can rewrite it.
    let written = state.get_variable_len_extension::<TokenMetadata>().unwrap();
    assert_eq!(
        (written.name.as_str(), written.symbol.as_str()),
        (Gear::Hammer.name(), TICKET_SYMBOL)
    );
    assert_eq!(Option::<Pubkey>::from(written.update_authority), None);
    let found = [
        ("map", Gear::Hammer.found_in().unwrap().to_string()),
        ("run", run.to_string()),
        ("found by", host.pubkey().to_string()),
    ]
    .map(|(key, value)| (key.to_string(), value));
    assert_eq!(written.additional_metadata, found);
}

#[test]
fn no_payout_waits_for_a_ticket() {
    let (mut w, host, run) = with_the_hammer(true);
    // Paid out already. The ticket waits on the contract until it is written.
    assert!(w.pocket(&host.pubkey()) > POCKET - PURSE);
    assert_eq!(w.contract(&host.pubkey(), Hero::Garrick).ticket_run, run);

    w.mint_ticket(&host.pubkey()).unwrap();
    assert!(!w.contract(&host.pubkey(), Hero::Garrick).ticket_due());
}

#[test]
fn a_hammer_gives_one_ticket() {
    let (mut w, host, _) = with_the_hammer(true);
    w.mint_ticket(&host.pubkey()).unwrap();
    let again = w.mint_ticket(&host.pubkey());
    assert!(again.unwrap_err().contains("NoTicket"));
}

#[test]
fn the_hammer_stays_inside_with_whoever_did_not_get_out() {
    let (mut w, host, _) = with_the_hammer(false);
    let none = w.mint_ticket(&host.pubkey());
    assert!(none.unwrap_err().contains("NoTicket"));
}

#[test]
fn a_ticket_only_ever_goes_to_the_heros_own_wallet() {
    let (mut w, host, _) = with_the_hammer(true);
    let thief = Keypair::new();
    let honest = w.ticket_for(&host.pubkey());
    let theirs = accounts::MintTicket {
        wallet: thief.pubkey(),
        ticket: ticket_address(&thief.pubkey(), &honest.mint),
        ..honest
    };
    fails_with(w.mint_ticket_with(theirs), "ConstraintAddress");
}

#[test]
fn its_address_says_what_it_is_and_nobody_names_another() {
    let (mut w, host, run) = with_the_hammer(true);
    let (mint, _) = ticket_mint(Gear::Hammer, &run, &host.pubkey());
    assert_eq!(w.ticket_for(&host.pubkey()).mint, mint);

    // A ticket for a ring is not what waits on the contract.
    let (ring, _) = ticket_mint(Gear::Ring, &run, &host.pubkey());
    let forged = accounts::MintTicket {
        mint: ring,
        ticket: ticket_address(&host.pubkey(), &ring),
        ..w.ticket_for(&host.pubkey())
    };
    fails_with(w.mint_ticket_with(forged), "ConstraintSeeds");
    assert_eq!(w.mint_ticket(&host.pubkey()).unwrap(), mint);
}

#[test]
fn nothing_is_written_out_while_the_run_is_on() {
    let (mut w, host, run) = alone();
    w.set_player(run, &host, |player| player.find = Gear::Hammer);
    w.spirit_away(run, &host);
    let early = w.mint_ticket(&host.pubkey());
    assert!(early.unwrap_err().contains("NoTicket"));
}
