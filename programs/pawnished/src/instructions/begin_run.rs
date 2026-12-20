use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::anchor::vrf_callback;

use crate::{dice::Dice, map::Map, market::Good, monsters::Monsters, state::*};

/// Only the oracle can send this: it is the answer to `ready_run`. The
/// player accounts follow in seat order, as `ready_run` named them.
#[vrf_callback]
#[derive(Accounts)]
pub struct BeginRun<'info> {
    #[account(mut)]
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
}

pub fn handle_begin_run<'info>(
    ctx: Context<'info, BeginRun<'info>>,
    randomness: [u8; 32],
) -> Result<()> {
    let run = &mut ctx.accounts.run;
    // Every page of the room may have asked. The first answer counts, and
    // the others must not fail, or the oracle would send them again.
    if run.phase != Phase::Starting {
        return Ok(());
    }
    run.begin(Clock::get()?.slot)?;

    // The map first: where everyone and everything stands depends on it.
    let mut dice = Dice::new(&randomness);
    run.layout = dice.below(Map::layouts(run.dungeon, run.room).len() as u64) as u8;
    let map = Map::of(run);
    let monsters = &mut ctx.accounts.monsters;
    for mut player in PlayerState::load_all(run, ctx.remaining_accounts)? {
        (player.x, player.y) = map.spawn(player.seat as usize);
        // A writ brought from town is in force from the first step.
        monsters.writs[player.seat as usize] = player.wares[Ware::Writ as usize] > 0;
        player.exit(&crate::ID)?;
    }

    monsters.place(run, &mut dice);
    for good in Good::ALL {
        monsters.markets[good as usize].open(good, &mut dice);
    }
    monsters.loot_left = run.loot_budget();
    monsters.dice = dice;
    Ok(())
}
