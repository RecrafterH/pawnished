use anchor_lang::prelude::*;

use crate::{map::Map, monsters::Monsters, state::*};

/// Anyone may send this. The player accounts follow in seat order and are
/// written to, which the rollup only allows once they have all arrived: the
/// clock can't start without someone.
#[derive(Accounts)]
pub struct BeginRun<'info> {
    #[account(mut)]
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
}

pub fn handle_begin_run<'info>(ctx: Context<'info, BeginRun<'info>>) -> Result<()> {
    let run = &mut ctx.accounts.run;
    run.begin(Clock::get()?.slot)?;

    let map = Map::of(run.room);
    ctx.accounts.monsters.place(map);
    for mut player in PlayerState::load_all(run, ctx.remaining_accounts)? {
        (player.x, player.y) = map.spawn(player.seat as usize);
        player.exit(&crate::ID)?;
    }
    Ok(())
}
