use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::anchor::vrf_callback;

use crate::{dice::Dice, map::Map, monsters::Monsters, state::*};

/// Only the oracle can send this: it is the answer to `ready_run`.
#[vrf_callback]
#[derive(Accounts)]
pub struct BeginRun<'info> {
    #[account(mut)]
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
}

pub fn handle_begin_run(ctx: Context<BeginRun>, randomness: [u8; 32]) -> Result<()> {
    let run = &mut ctx.accounts.run;
    // Every page of the room may have asked. The first answer counts, and
    // the others must not fail, or the oracle would send them again.
    if run.phase != Phase::Starting {
        return Ok(());
    }
    run.begin(Clock::get()?.slot)?;

    let mut dice = Dice::new(&randomness);
    let monsters = &mut ctx.accounts.monsters;
    monsters.place(Map::of(run.room), &mut dice);
    monsters.market.open(&mut dice);
    monsters.dust_left = run.dust_budget();
    monsters.dice = dice;
    Ok(())
}
