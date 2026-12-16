use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};
use ephemeral_rollups_sdk::{anchor::delegate, cpi::DelegateConfig};

use crate::{constants::*, error::PawnError, heller, state::*};

/// Closes the lobby. The vault puts what the monsters can pay into the
/// escrow, then the run and its monsters go to the rollup.
#[delegate]
#[derive(Accounts)]
pub struct StartRun<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub caller: Signer<'info>,
    /// CHECK: ours until it starts, and loaded as a `Run` in the handler. It
    /// can't be typed here: Anchor would write to it after the handover.
    #[account(mut, del, owner = crate::ID @ PawnError::AlreadyStarted)]
    pub run: UncheckedAccount<'info>,
    /// CHECK: the run's monsters, by their address. They go along.
    #[account(mut, del, seeds = [MONSTERS_SEED, run.key().as_ref()], bump)]
    pub monsters: UncheckedAccount<'info>,
    #[account(seeds = [BANK_SEED], bump = bank.bump)]
    pub bank: Account<'info, Bank>,
    #[account(mut, seeds = [VAULT_SEED], bump = bank.vault_bump)]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, seeds = [ESCROW_SEED, run.key().as_ref()], bump)]
    pub escrow: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

pub fn handle_start_run(ctx: Context<StartRun>) -> Result<()> {
    let mut run = Run::try_deserialize(&mut &ctx.accounts.run.try_borrow_data()?[..])?;
    run.start(ctx.accounts.caller.key(), Clock::get()?.unix_timestamp)?;
    run.try_serialize(&mut &mut ctx.accounts.run.try_borrow_mut_data()?[..])?;

    let budget = run.drop_budget();
    require!(ctx.accounts.vault.amount >= budget, PawnError::VaultShort);
    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.vault,
        &ctx.accounts.escrow,
        ctx.accounts.bank.to_account_info(),
        &[&[BANK_SEED, &[ctx.accounts.bank.bump]]],
        budget,
    )?;

    let rollup = || DelegateConfig {
        validator: Some(run.region.validator()),
        ..Default::default()
    };
    ctx.accounts.delegate_run(
        &ctx.accounts.payer,
        &[RUN_SEED, run.creator.as_ref(), &run.run_id.to_le_bytes()],
        rollup(),
    )?;
    ctx.accounts.delegate_monsters(
        &ctx.accounts.payer,
        &[MONSTERS_SEED, ctx.accounts.run.key().as_ref()],
        rollup(),
    )?;
    Ok(())
}
