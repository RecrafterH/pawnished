use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::{constants::*, error::PawnError, gear, heller, monsters::Monsters, state::*};

/// Opens a lobby and seats its creator as host. Their purse goes into the
/// run's escrow, which the run itself signs for.
#[derive(Accounts)]
#[instruction(run_id: u64, room: RoomSize, dungeon: Dungeon, region: Region, purse: u64, hero: Hero)]
pub struct CreateRun<'info> {
    /// Pays rent and fees. Can be the team's fee payer, so a player needs no SOL.
    #[account(mut)]
    pub payer: Signer<'info>,
    pub wallet: Signer<'info>,
    #[account(
        init,
        payer = payer,
        space = 8 + Run::INIT_SPACE,
        seeds = [RUN_SEED, wallet.key().as_ref(), &run_id.to_le_bytes()],
        bump
    )]
    pub run: Account<'info, Run>,
    #[account(
        init,
        payer = payer,
        space = 8 + Monsters::INIT_SPACE,
        seeds = [MONSTERS_SEED, run.key().as_ref()],
        bump
    )]
    // On the heap: with it, the accounts would not fit this instruction's stack.
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(
        init,
        payer = payer,
        space = 8 + PlayerState::INIT_SPACE,
        seeds = [PLAYER_SEED, run.key().as_ref(), wallet.key().as_ref()],
        bump
    )]
    pub player: Account<'info, PlayerState>,
    /// Opened the first time a wallet goes down with this debtor.
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Contract::INIT_SPACE,
        seeds = [CONTRACT_SEED, wallet.key().as_ref(), &[hero as u8]],
        bump
    )]
    pub contract: Account<'info, Contract>,
    /// Opened the first time a wallet goes down at all.
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Record::INIT_SPACE,
        seeds = [RECORD_SEED, wallet.key().as_ref()],
        bump
    )]
    pub record: Box<Account<'info, Record>>,
    #[account(seeds = [BANK_SEED], bump = bank.bump, has_one = mint)]
    pub bank: Account<'info, Bank>,
    pub mint: Account<'info, Mint>,
    #[account(
        init,
        payer = payer,
        seeds = [ESCROW_SEED, run.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = run
    )]
    pub escrow: Account<'info, TokenAccount>,
    #[account(mut, token::mint = mint, token::authority = wallet)]
    pub wallet_heller: Account<'info, TokenAccount>,
    /// What the wallet bought in town: the hero takes out of it what they
    /// may carry. Opened empty the first time a wallet goes down.
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Bag::INIT_SPACE,
        seeds = [BAG_SEED, wallet.key().as_ref()],
        bump
    )]
    pub bag: Box<Account<'info, Bag>>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[allow(clippy::too_many_arguments)]
pub fn handle_create_run<'info>(
    ctx: Context<'info, CreateRun<'info>>,
    run_id: u64,
    room: RoomSize,
    dungeon: Dungeon,
    region: Region,
    purse: u64,
    hero: Hero,
    session: Pubkey,
) -> Result<()> {
    require!(PURSES.contains(&purse), PawnError::BadPurse);

    let wallet = ctx.accounts.wallet.key();
    let rent_payer = ctx.accounts.payer.key();
    let run_key = ctx.accounts.run.key();
    let run = &mut ctx.accounts.run;
    run.set_inner(Run {
        creator: wallet,
        run_id,
        host: wallet,
        rent_payer,
        room,
        dungeon,
        layout: 0,
        region,
        purse,
        phase: Phase::Lobby,
        seats: [Pubkey::default(); MAX_SEATS],
        opened_at: Clock::get()?.unix_timestamp,
        started_at: 0,
        ends_at_slot: 0,
        bump: ctx.bumps.run,
        escrow_bump: ctx.bumps.escrow,
    });
    let seat = run.sit(wallet)?;

    let monsters = &mut ctx.accounts.monsters;
    monsters.run = run_key;
    monsters.bump = ctx.bumps.monsters;

    let player = PlayerState::new(
        run_key,
        wallet,
        session,
        rent_payer,
        seat,
        hero,
        ctx.bumps.player,
    );
    ctx.accounts.player.set_inner(player);
    let player = ctx.accounts.player.key();
    let (worn, arm_left) = gear::put_on(&wallet, player, ctx.remaining_accounts)?;
    ctx.accounts.player.worn = worn;
    ctx.accounts.player.arm_left = arm_left;
    let bag = &mut ctx.accounts.bag;
    bag.wallet = wallet;
    bag.bump = ctx.bumps.bag;
    bag.pack(&mut ctx.accounts.player, room);
    let contract = &mut ctx.accounts.contract;
    contract.wallet = wallet;
    contract.hero = hero;
    contract.bump = ctx.bumps.contract;
    let record = &mut ctx.accounts.record;
    record.wallet = wallet;
    record.bump = ctx.bumps.record;

    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.wallet_heller,
        &ctx.accounts.escrow,
        ctx.accounts.wallet.to_account_info(),
        &[],
        purse,
    )
}
