use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use crate::{constants::*, error::PawnError, gear, heller, state::*};

/// Takes the first empty seat and puts the room's purse into the escrow.
/// The player account's address holds the run and the wallet, so nobody can
/// sit twice in one room. The guest names the purse they agreed to: a host
/// can close a room and open it again at the same address with a larger one.
#[derive(Accounts)]
#[instruction(hero: Hero)]
pub struct JoinRun<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub wallet: Signer<'info>,
    #[account(
        mut,
        seeds = [RUN_SEED, run.creator.as_ref(), &run.run_id.to_le_bytes()],
        bump = run.bump
    )]
    pub run: Account<'info, Run>,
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
    #[account(mut, seeds = [ESCROW_SEED, run.key().as_ref()], bump = run.escrow_bump)]
    pub escrow: Account<'info, TokenAccount>,
    #[account(mut, token::mint = escrow.mint, token::authority = wallet)]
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

pub fn handle_join_run<'info>(
    ctx: Context<'info, JoinRun<'info>>,
    hero: Hero,
    purse: u64,
    session: Pubkey,
) -> Result<()> {
    require!(purse == ctx.accounts.run.purse, PawnError::PurseChanged);
    let wallet = ctx.accounts.wallet.key();
    let seat = ctx.accounts.run.sit(wallet)?;
    let player = PlayerState::new(
        ctx.accounts.run.key(),
        wallet,
        session,
        ctx.accounts.payer.key(),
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
    bag.pack(&mut ctx.accounts.player, ctx.accounts.run.room);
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
        ctx.accounts.run.purse,
    )
}
