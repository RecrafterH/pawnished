use anchor_lang::prelude::*;

use crate::{constants::*, state::*};

/// Takes the first empty seat. The player account's address holds the run and
/// the wallet, so nobody can sit twice in one room.
#[derive(Accounts)]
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
    pub system_program: Program<'info, System>,
}

pub fn handle_join_run(ctx: Context<JoinRun>, hero: Hero) -> Result<()> {
    let wallet = ctx.accounts.wallet.key();
    let seat = ctx.accounts.run.sit(wallet)?;
    ctx.accounts.player.set_inner(PlayerState {
        run: ctx.accounts.run.key(),
        wallet,
        rent_payer: ctx.accounts.payer.key(),
        seat,
        hero,
        bump: ctx.bumps.player,
    });
    Ok(())
}
