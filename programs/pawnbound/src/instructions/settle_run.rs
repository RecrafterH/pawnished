use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::{
    anchor::commit,
    ephem::{FoldableIntentBuilder, MagicIntentBundleBuilder},
};

use crate::{constants::*, error::PawnError, map::Map, monsters::Monsters, state::*};

/// Ends a run and sends it back to Solana with its monsters. Anyone may send
/// this once time is up or nobody is left inside, and for a run that never
/// began once its start has taken too long. For a run that was played, the
/// player accounts follow in seat order and are only read.
#[commit]
#[derive(Accounts)]
pub struct SettleRun<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut)]
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
}

pub fn handle_settle_run<'info>(ctx: Context<'info, SettleRun<'info>>) -> Result<()> {
    let run = &mut ctx.accounts.run;
    let monsters = &mut ctx.accounts.monsters;
    let clock = Clock::get()?;

    match run.phase {
        // The lobby closed on Solana's clock and this is the rollup's. They
        // can be a few seconds apart, which a minute absorbs.
        Phase::Starting => require!(
            clock.unix_timestamp >= run.started_at + START_SECONDS,
            PawnError::NotOver
        ),
        Phase::Running => {
            // The last ticks decide who is still alive, so they come first.
            let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
            let due = run.ticks_at(clock.slot);
            monsters.catch_up(Map::of(run.room), &players, due);
            // Once everyone has fallen or left, the ticks still owed change nothing.
            if !players.iter().all(|p| monsters.is_out(p)) {
                require!(monsters.ticks == due, PawnError::TicksBehind);
                require!(clock.slot >= run.ends_at_slot, PawnError::NotOver);
            }
        }
        Phase::Lobby | Phase::Ended => return err!(PawnError::NotRunning),
    }
    run.phase = Phase::Ended;

    // What goes back to Solana is the account data, so it is written now.
    run.exit(&crate::ID)?;
    monsters.exit(&crate::ID)?;
    MagicIntentBundleBuilder::new(
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.magic_context.to_account_info(),
        ctx.accounts.magic_program.to_account_info(),
    )
    .commit_and_undelegate(&[run.to_account_info(), monsters.to_account_info()])
    .build_and_invoke()?;
    Ok(())
}
