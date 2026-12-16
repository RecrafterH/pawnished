use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::{anchor::delegate, cpi::DelegateConfig};

use crate::{constants::*, error::PawnError, state::*};

/// Anyone may pay for this, so a player who has gone quiet can't hold up
/// the rest of the room.
#[delegate]
#[derive(Accounts)]
pub struct DelegatePlayer<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    /// CHECK: the player's own run, see the handler. Only `start_run` hands a
    /// run to the delegation program, so this owner means the lobby is closed.
    #[account(owner = ephemeral_rollups_sdk::id() @ PawnError::NotStarting)]
    pub run: UncheckedAccount<'info>,
    /// CHECK: ours, and loaded as a `PlayerState` in the handler. It can't be
    /// typed here: Anchor would write to it after the handover.
    #[account(mut, del, owner = crate::ID)]
    pub player: UncheckedAccount<'info>,
}

pub fn handle_delegate_player(ctx: Context<DelegatePlayer>) -> Result<()> {
    let player = PlayerState::try_deserialize(&mut &ctx.accounts.player.try_borrow_data()?[..])?;
    require_keys_eq!(player.run, ctx.accounts.run.key(), PawnError::WrongPlayers);
    let run = Run::try_deserialize(&mut &ctx.accounts.run.try_borrow_data()?[..])?;

    ctx.accounts.delegate_player(
        &ctx.accounts.payer,
        &[PLAYER_SEED, player.run.as_ref(), player.wallet.as_ref()],
        DelegateConfig {
            validator: Some(run.region.validator()),
            ..Default::default()
        },
    )?;
    Ok(())
}
