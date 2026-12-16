use anchor_lang::prelude::*;

use crate::{error::PawnError, map::Map, monsters::Monsters, state::*};

/// Anyone may send this, as often as they like: it only moves the monsters
/// from their last tick toward the clock. The player accounts follow in seat
/// order and are only read.
#[derive(Accounts)]
pub struct TickRun<'info> {
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
}

pub fn handle_tick_run<'info>(ctx: Context<'info, TickRun<'info>>) -> Result<()> {
    let run = &ctx.accounts.run;
    require!(run.phase == Phase::Running, PawnError::NotRunning);
    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let due = run.ticks_at(Clock::get()?.slot);
    ctx.accounts
        .monsters
        .catch_up(Map::of(run.room), &players, due);
    Ok(())
}
