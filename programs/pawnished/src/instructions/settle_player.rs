use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::{
    anchor::commit,
    ephem::{FoldableIntentBuilder, MagicIntentBundleBuilder},
};

use crate::{error::PawnError, state::*};

/// Sends one player of an ended run back to Solana. Anyone may send this, so
/// a player who has gone quiet is not left on the rollup.
#[commit]
#[derive(Accounts)]
pub struct SettlePlayer<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_settle_player(ctx: Context<SettlePlayer>) -> Result<()> {
    require!(ctx.accounts.run.phase == Phase::Ended, PawnError::NotOver);
    MagicIntentBundleBuilder::new(
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.magic_context.to_account_info(),
        ctx.accounts.magic_program.to_account_info(),
    )
    .commit_and_undelegate(&[ctx.accounts.player.to_account_info()])
    .build_and_invoke()?;
    Ok(())
}
