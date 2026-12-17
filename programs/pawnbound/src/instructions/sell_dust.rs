use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, map::Map, monsters::Monsters, state::*};

/// Sells all the dust in the pouch at the Merchant's stall, at his price of
/// the moment and less his fee. The sale presses the price down for
/// everyone in the room, which is why it writes the monsters' account,
/// where the market is kept. No HELLER moves: like every win, the proceeds
/// are a number in the run until it is settled on Solana.
#[derive(Accounts)]
pub struct SellDust<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

/// `min_heller` is the least the player is willing to take: someone else's
/// sale may land first and press the price down.
pub fn handle_sell_dust(ctx: Context<SellDust>, min_heller: u64) -> Result<()> {
    let run = &ctx.accounts.run;
    let monsters = &mut ctx.accounts.monsters;
    let player = &mut ctx.accounts.player;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    player.check_present(monsters)?;
    require!(
        Map::of(run.room).at_merchant(player.x, player.y),
        PawnError::NoMerchant
    );
    require!(player.dust > 0, PawnError::NoDust);

    let price = monsters
        .market
        .sell(run.tide_seed(), run.ticks_at(slot), player.dust, run.purse);
    let paid = player.dust * price / 10_000 * (100 - MERCHANT_FEE_PERCENT) / 100;
    require!(paid >= min_heller, PawnError::WorseDeal);
    player.heller += paid;
    player.dust = 0;
    Ok(())
}
