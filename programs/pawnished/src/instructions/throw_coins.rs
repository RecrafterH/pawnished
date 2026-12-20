use anchor_lang::prelude::*;

use crate::{error::PawnError, monsters::Monsters, state::*};

/// A hero the Usurer is after throws coins in his way, and he stops to pick
/// them up. The coins are gone from what the hero carries, which leaves the
/// debt a larger share of it: time is all a throw buys. No HELLER moves:
/// what was thrown stays in the run's escrow and returns to the vault.
#[derive(Accounts)]
pub struct ThrowCoins<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_throw_coins(ctx: Context<ThrowCoins>) -> Result<()> {
    let run = &ctx.accounts.run;
    let monsters = &mut ctx.accounts.monsters;
    let player = &mut ctx.accounts.player;
    require!(run.in_play(Clock::get()?.slot), PawnError::NotRunning);
    player.check_present(monsters)?;
    monsters.hold_off(player.seat)?;
    player.thrown += run.throw_cost(player, monsters);
    Ok(())
}
