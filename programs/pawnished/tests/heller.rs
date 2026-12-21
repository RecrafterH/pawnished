mod common;

use {
    anchor_lang::solana_program::system_program,
    anchor_spl::{associated_token, token},
    common::*,
    pawnished::{
        accounts, instruction as ix, DEATH_BURN_PERCENT, FAUCET_FLOOR, FAUCET_HELLER, HELLER,
        HELLER_DECIMALS, KEPT_ON_DEATH_PERCENT, LOAN_PURSES, MASTER_DUST_PERCENT,
        SLIME_DROP_PERCENT, START_SECONDS, TOLL_BURN_PERCENT,
    },
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;

/// What the vault lends a run on a map: the drop of every slime and every
/// chest and the Mintmaster's hoard, as large as the biggest loan can make
/// them.
fn budget(room: RoomSize) -> u64 {
    let map = first_map(room);
    let drop = DROP * (1 + LOAN_PURSES);
    let hoard = room.master_health() as u64 * (drop * MASTER_DUST_PERCENT / 100);
    ((room.paid_kills() + map.chests() as u64) * drop + hoard) * pawnished::PRICE_CEILING_BPS
        / 10_000
}

#[test]
fn only_the_team_opens_the_bank_and_only_once() {
    let mut w = World::bare();
    let stranger = Keypair::new();
    w.svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();
    fails_with(w.open_bank_as(&stranger, w.mint), "NotTheTeam");

    // A program nobody can upgrade any more has no team to open it either.
    w.set_upgrade_authority(None);
    fails_with(w.open_bank(w.mint), "NotTheTeam");

    w.set_upgrade_authority(Some(w.team.pubkey()));
    w.open_bank(w.mint).unwrap();
    assert_eq!(
        w.read::<pawnished::Bank>(Base, &bank_address()).mint,
        w.mint
    );
    assert!(w.open_bank(w.mint).is_err());
}

#[test]
fn the_bank_only_takes_a_mint_nobody_controls() {
    let mut w = World::bare();
    let team = w.team.pubkey();
    let [nine_decimals, mintable] = [Pubkey::new_unique(), Pubkey::new_unique()];
    w.put_mint(nine_decimals, 9, None);
    w.put_mint(mintable, HELLER_DECIMALS, Some(team));
    for mint in [nine_decimals, mintable] {
        fails_with(w.open_bank(mint), "BadMint");
    }
}

#[test]
fn the_faucet_fills_up_a_wallet_that_is_too_poor_for_a_run() {
    let mut w = World::new();
    let [newcomer, poor, fine] = humans();
    assert_eq!(w.pocket(&newcomer.pubkey()), 0);
    w.claim(&newcomer).unwrap();
    assert_eq!(w.pocket(&newcomer.pubkey()), FAUCET_HELLER);
    fails_with(w.claim(&newcomer), "NotInNeed");

    let held = FAUCET_FLOOR - 1;
    let pocket = w.put_heller_account(&poor.pubkey());
    w.fund(&pocket, held);
    w.claim(&poor).unwrap();
    assert_eq!(w.pocket(&poor.pubkey()), FAUCET_HELLER);
    assert_eq!(
        w.heller(&faucet_address()),
        FAUCET - FAUCET_HELLER - (FAUCET_HELLER - held)
    );

    let pocket = w.put_heller_account(&fine.pubkey());
    w.fund(&pocket, FAUCET_FLOOR);
    fails_with(w.claim(&fine), "NotInNeed");
}

#[test]
fn only_the_house_pays_for_the_faucet() {
    let mut w = World::new();
    let [script] = humans();
    // Someone paying their own fee for free coins is turned away: the
    // allowance the house gives each visitor would mean nothing otherwise.
    let claim = instruction(
        accounts::ClaimHeller {
            payer: script.pubkey(),
            wallet: script.pubkey(),
            bank: bank_address(),
            mint: w.mint,
            faucet: faucet_address(),
            wallet_heller: w.heller_address(&script.pubkey()),
            token_program: token::ID,
            associated_token_program: associated_token::ID,
            system_program: system_program::ID,
        },
        ix::ClaimHeller {},
    );
    w.svm.airdrop(&script.pubkey(), 1_000_000_000).unwrap();
    fails_with(w.send_to(Base, claim, &[&script]), "NotTheHouse");
    assert_eq!(w.pocket(&script.pubkey()), 0);
    w.claim(&script).unwrap();
    assert_eq!(w.pocket(&script.pubkey()), FAUCET_HELLER);
}

#[test]
fn an_empty_faucet_gives_nothing() {
    let mut w = World::bare();
    w.open_bank(w.mint).unwrap();
    w.fund(&faucet_address(), FAUCET_HELLER - 1);
    fails_with(w.claim(&Keypair::new()), "FaucetEmpty");
}

#[test]
fn sitting_down_puts_the_purse_in_escrow_and_leaving_returns_it() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    assert_eq!(w.heller(&escrow_address(&run)), 2 * PURSE);
    for who in [&host, &guest] {
        assert_eq!(w.pocket(&who.pubkey()), POCKET - PURSE);
    }

    w.leave(run, &host, team).unwrap();
    assert_eq!(w.pocket(&host.pubkey()), POCKET);
    assert_eq!(w.heller(&escrow_address(&run)), PURSE);

    w.leave(run, &guest, team).unwrap();
    assert_eq!(w.pocket(&guest.pubkey()), POCKET);
    assert_eq!(w.balance(&escrow_address(&run)), 0);
    assert_eq!(w.heller(&vault_address()), VAULT);
}

#[test]
fn a_coin_dropped_into_the_escrow_keeps_nobody_in_the_lobby() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    w.fund(&escrow_address(&run), 1);

    w.leave(run, &host, team).unwrap();
    assert_eq!(w.pocket(&host.pubkey()), POCKET);
    // The escrow has to be empty to close, so the last one out gets the coin.
    w.leave(run, &guest, team).unwrap();
    assert_eq!(w.pocket(&guest.pubkey()), POCKET + 1);
    assert_eq!(w.balance(&escrow_address(&run)), 0);
}

#[test]
fn nobody_sits_down_without_the_purse() {
    let mut w = World::new();
    let [host, poor] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.put_heller_account(&poor.pubkey());
    w.fund(&w.heller_address(&poor.pubkey()), PURSE - 1);

    fails_with(w.join(run, &poor), "insufficient funds");
    assert_eq!(w.read::<Run>(Base, &run).humans(), 1);
    assert_eq!(w.pocket(&poor.pubkey()), PURSE - 1);
}

#[test]
fn a_purse_is_paid_from_the_players_own_heller() {
    let mut w = World::new();
    let [host, guest, rich] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    let riches = w.put_heller_account(&rich.pubkey());
    w.fund(&riches, POCKET);

    let team = w.team.pubkey();
    let session = guest.pubkey();
    let join = |wallet_heller| accounts::JoinRun {
        payer: team,
        wallet: guest.pubkey(),
        run,
        player: player_address(&run, &guest.pubkey()),
        contract: contract_address(&guest.pubkey(), Hero::Wren),
        record: record_address(&guest.pubkey()),
        escrow: escrow_address(&run),
        wallet_heller,
        bag: bag_address(&guest.pubkey()),
        token_program: anchor_spl::token::ID,
        system_program: anchor_lang::solana_program::system_program::ID,
    };
    let (hero, purse) = (Hero::Wren, PURSE);
    fails_with(
        w.send(
            join(riches),
            ix::JoinRun {
                hero,
                purse,
                session,
            },
            &guest,
        ),
        "ConstraintTokenOwner",
    );

    // Coins of some other mint are not HELLER.
    let other_mint = Pubkey::new_unique();
    w.put_mint(other_mint, HELLER_DECIMALS, None);
    let real_mint = std::mem::replace(&mut w.mint, other_mint);
    let fake = w.put_heller_account(&guest.pubkey());
    w.fund(&fake, POCKET);
    w.mint = real_mint;
    fails_with(
        w.send(
            join(fake),
            ix::JoinRun {
                hero,
                purse,
                session,
            },
            &guest,
        ),
        "ConstraintTokenMint",
    );
    assert_eq!(w.heller(&riches), POCKET);
}

#[test]
fn the_vault_lends_a_run_what_its_monsters_can_pay() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Solo, PURSE).unwrap();
    w.start(run, &host).unwrap();

    let lent = budget(RoomSize::Solo);
    assert_eq!(w.heller(&vault_address()), VAULT - lent);
    assert_eq!(w.heller(&escrow_address(&run)), PURSE + lent);
}

#[test]
fn a_run_does_not_start_on_a_vault_that_cannot_cover_it() {
    let mut w = World::bare();
    w.open_bank(w.mint).unwrap();
    w.fund(&vault_address(), budget(RoomSize::Solo) - 1);
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Solo, PURSE).unwrap();

    fails_with(w.start(run, &host), "VaultShort");
    w.fund(&vault_address(), 1);
    w.start(run, &host).unwrap();
    assert_eq!(w.heller(&vault_address()), 0);
}

#[test]
fn a_fallen_hero_keeps_part_of_the_purse_and_nothing_they_won() {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    // They sell the dust, so that it is HELLER they fall with.
    w.place(run, &host, merchant(RoomSize::Squad));
    w.sell(run, &host, 0).unwrap();
    let won = w.player(run, &host).heller;
    assert!(won > 0);
    w.place(run, &host, (8, 3));
    fall(&mut w, run, &host);
    w.bring_home(run, &[host.pubkey()]);

    let kept = PURSE * KEPT_ON_DEATH_PERCENT / 100;
    let burned = (PURSE - kept + won) * DEATH_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + kept);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
    // The lost part of the purse goes to the vault, less what was burned.
    // What the dust fetched was the vault's own to begin with.
    assert_eq!(w.heller(&vault_address()), VAULT + PURSE - kept - burned);
}

#[test]
fn in_a_duel_each_is_paid_for_their_own_fate() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    retreat(&mut w, run, &guest);
    while !w.monsters(run).is_dead(0) {
        w.ticks(run, 1);
    }
    // The guest waits until the toll is low and walks out.
    wait_at_the_gate(&mut w, run, &guest, 90);
    let toll = w.toll_due(run, &guest);
    w.leave_run(run, &guest, 0).unwrap();
    w.run_out(run);
    w.bring_home(run, &[guest.pubkey(), host.pubkey()]);

    let kept = PURSE * KEPT_ON_DEATH_PERCENT / 100;
    let burned = (PURSE - kept) * DEATH_BURN_PERCENT / 100 + toll * TOLL_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&guest.pubkey()), POCKET - toll);
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + kept);
    assert_eq!(
        w.heller(&vault_address()),
        VAULT + PURSE - kept + toll - burned
    );
    assert_eq!(w.supply(), VAULT + FAUCET + 2 * POCKET - burned);
}

#[test]
fn a_run_that_is_called_off_returns_every_purse() {
    let mut w = World::new();
    let [host, guest] = humans();
    w.wait_seconds(1_000);
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    w.start(run, &host).unwrap();
    w.delegate(run, player_address(&run, &host.pubkey()))
        .unwrap();
    w.wait_seconds(START_SECONDS);

    let team = w.team.pubkey();
    w.settle(run).unwrap();
    w.close(run, &guest.pubkey(), team).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();
    w.close(run, &host.pubkey(), team).unwrap();

    for who in [&host, &guest] {
        assert_eq!(w.pocket(&who.pubkey()), POCKET);
        // It was no run, and is on nobody's record.
        assert_eq!(w.record(&who.pubkey()).runs, 0);
    }
    assert_eq!(w.heller(&vault_address()), VAULT);
    assert_eq!(w.supply(), VAULT + FAUCET + 2 * POCKET);
}

#[test]
fn a_payout_only_ever_goes_to_the_players_own_wallet() {
    let mut w = World::new();
    let [host, thief] = humans();
    let team = w.team.pubkey();
    let run = w.played_out(&host);
    let loot = w.put_heller_account(&thief.pubkey());

    fails_with(
        w.close_with(accounts::ClosePlayer {
            wallet_heller: loot,
            ..w.closing(run, &host.pubkey(), team)
        }),
        "ConstraintTokenOwner",
    );
    // The vault of a run is the game's own, not one the sender names.
    fails_with(
        w.close_with(accounts::ClosePlayer {
            vault: loot,
            ..w.closing(run, &host.pubkey(), team)
        }),
        "ConstraintSeeds",
    );
    w.close(run, &host.pubkey(), team).unwrap();
    assert_eq!(w.heller(&loot), 0);
    // Left standing at their spawn, the host fell to the slimes around it.
    let kept = PURSE * KEPT_ON_DEATH_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + kept);
}

#[test]
fn one_heller_is_a_million_units() {
    assert_eq!(HELLER, 10u64.pow(HELLER_DECIMALS as u32));
}
