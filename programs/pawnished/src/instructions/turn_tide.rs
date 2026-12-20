use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::anchor::vrf_callback;

use crate::{constants::*, dice::Dice, market::Good, monsters::Monsters, state::*};

/// Only the oracle can send this: it is the answer to `ask_tide`.
#[vrf_callback]
#[derive(Accounts)]
pub struct TurnTide<'info> {
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
}

pub fn handle_turn_tide(ctx: Context<TurnTide>, randomness: [u8; 32]) -> Result<()> {
    let run = &ctx.accounts.run;
    // An answer that comes after the run is over has nothing left to move.
    if run.phase != Phase::Running {
        return Ok(());
    }
    let wave = run.ticks_at(Clock::get()?.slot) / TIDE_TICKS;
    let monsters = &mut ctx.accounts.monsters;
    let mut dice = Dice::new(&randomness);
    for good in Good::ALL {
        monsters.markets[good as usize].turn(good, wave, &mut dice);
    }
    monsters.dice = dice;
    Ok(())
}
