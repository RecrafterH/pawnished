use anchor_lang::prelude::*;

use crate::{error::PawnError, map::Map, monsters::Monsters, state::*};

/// A loan from the Usurer, taken at one of his stalls. Like a step, it
/// writes only the borrower's own account. No HELLER moves: the loan is a
/// number in the run, and the debt is settled out of what the hero carries
/// when the run is over.
#[derive(Accounts)]
pub struct Borrow<'info> {
    pub wallet: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(has_one = run)]
    pub monsters: Account<'info, Monsters>,
    #[account(mut, has_one = run, has_one = wallet)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_borrow(ctx: Context<Borrow>, amount: u64) -> Result<()> {
    let run = &ctx.accounts.run;
    let player = &mut ctx.accounts.player;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    require!(slot < run.gate_opens_at_slot(), PawnError::StallClosed);
    require!(!ctx.accounts.monsters.is_dead(player.seat), PawnError::Dead);
    require!(
        Map::of(run.room).at_stall(player.x, player.y),
        PawnError::NoStall
    );
    player.borrow(run.loan_limit(), amount, slot)
}
