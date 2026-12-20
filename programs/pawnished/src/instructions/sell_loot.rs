use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, map::Map, market::Good, monsters::Monsters, state::*};

/// Sells all of one good in the pouch at the Merchant's stall, at his price
/// for it of the moment and less his fee. The sale presses that price down
/// for everyone in the room, which is why it writes the monsters' account,
/// where the markets are kept. No HELLER moves: like every win, the
/// proceeds are a number in the run until it is settled on Solana.
#[derive(Accounts)]
pub struct SellLoot<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

/// `min_heller` is the least the player is willing to take: someone else's
/// sale may land first and press the price down.
pub fn handle_sell_loot(ctx: Context<SellLoot>, good: Good, min_heller: u64) -> Result<()> {
    let run = &ctx.accounts.run;
    let monsters = &mut ctx.accounts.monsters;
    let player = &mut ctx.accounts.player;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    player.check_present(monsters)?;
    require!(
        Map::of(run).at_merchant(player.x, player.y),
        PawnError::NoMerchant
    );
    let held = std::mem::take(&mut player.loot[good as usize]);
    require!(held > 0, PawnError::NothingToSell);

    let price = monsters.markets[good as usize].sell(good, run.ticks_at(slot), held, run.purse);
    let paid = held * price / 10_000 * (100 - MERCHANT_FEE_PERCENT) / 100;
    require!(paid >= min_heller, PawnError::WorseDeal);
    player.heller += paid;
    if good == Good::Plate {
        player.deeds.plate += paid;
    }
    Ok(())
}
