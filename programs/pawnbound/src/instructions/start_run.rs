use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::{anchor::delegate, cpi::DelegateConfig};

use crate::{constants::*, error::PawnError, state::*};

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
}

pub fn handle_start_run(ctx: Context<StartRun>) -> Result<()> {
    let mut run = Run::try_deserialize(&mut &ctx.accounts.run.try_borrow_data()?[..])?;
    run.start(ctx.accounts.caller.key(), Clock::get()?.unix_timestamp)?;
    run.try_serialize(&mut &mut ctx.accounts.run.try_borrow_mut_data()?[..])?;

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
