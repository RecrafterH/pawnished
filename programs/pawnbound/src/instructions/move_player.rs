use anchor_lang::prelude::*;

use crate::{error::PawnError, map::Map, state::*};

/// Writes only the mover's own account, so players never wait for each other.
#[derive(Accounts)]
pub struct MovePlayer<'info> {
    pub wallet: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run, has_one = wallet)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_move_player(
    ctx: Context<MovePlayer>,
    direction: Direction,
    number: u32,
) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    ctx.accounts
        .player
        .step(Map::of(run.room), direction, number, slot)
}
