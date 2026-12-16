use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, monsters::Monsters, state::*};

/// Gives up a seat before the run starts. The last one out closes the room.
#[derive(Accounts)]
pub struct LeaveLobby<'info> {
    pub wallet: Signer<'info>,
    #[account(
        mut,
        seeds = [RUN_SEED, run.creator.as_ref(), &run.run_id.to_le_bytes()],
        bump = run.bump
    )]
    pub run: Account<'info, Run>,
    #[account(
        mut,
        seeds = [MONSTERS_SEED, run.key().as_ref()],
        bump = monsters.bump
    )]
    pub monsters: Account<'info, Monsters>,
    #[account(
        mut,
        close = player_rent,
        seeds = [PLAYER_SEED, run.key().as_ref(), wallet.key().as_ref()],
        bump = player.bump
    )]
    pub player: Account<'info, PlayerState>,
    /// CHECK: only receives the rent it paid for the player account.
    #[account(mut, address = player.rent_payer @ PawnError::WrongRentPayer)]
    pub player_rent: UncheckedAccount<'info>,
    /// CHECK: only receives the rent it paid for the run and its monsters.
    #[account(mut, address = run.rent_payer @ PawnError::WrongRentPayer)]
    pub run_rent: UncheckedAccount<'info>,
}

pub fn handle_leave_lobby(ctx: Context<LeaveLobby>) -> Result<()> {
    let seat = ctx.accounts.player.seat;
    ctx.accounts.run.stand(seat)?;
    if ctx.accounts.run.humans() == 0 {
        let rent = ctx.accounts.run_rent.to_account_info();
        ctx.accounts.monsters.close(rent.clone())?;
        ctx.accounts.run.close(rent)?;
    }
    Ok(())
}
