use anchor_lang::prelude::*;

use crate::{constants::*, state::*};

#[derive(Accounts)]
pub struct StartRun<'info> {
    pub caller: Signer<'info>,
    #[account(
        mut,
        seeds = [RUN_SEED, run.creator.as_ref(), &run.run_id.to_le_bytes()],
        bump = run.bump
    )]
    pub run: Account<'info, Run>,
}

pub fn handle_start_run(ctx: Context<StartRun>) -> Result<()> {
    let caller = ctx.accounts.caller.key();
    ctx.accounts.run.start(caller, Clock::get()?.unix_timestamp)
}
