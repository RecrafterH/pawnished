use anchor_lang::prelude::*;

use crate::{error::PawnError, map::Map, state::*};

/// Anyone may send this. The player accounts follow in seat order and are
/// written to, which the rollup only allows once they have all arrived: the
/// clock can't start without someone.
#[derive(Accounts)]
pub struct BeginRun<'info> {
    #[account(mut)]
    pub run: Account<'info, Run>,
}

pub fn handle_begin_run<'info>(ctx: Context<'info, BeginRun<'info>>) -> Result<()> {
    let run = &mut ctx.accounts.run;
    run.begin(Clock::get()?.slot)?;
    require!(
        ctx.remaining_accounts.len() == run.humans(),
        PawnError::WrongPlayers
    );

    let map = Map::of(run.room);
    let taken = run
        .seats
        .iter()
        .enumerate()
        .filter(|(_, wallet)| **wallet != Pubkey::default());
    for ((seat, wallet), account) in taken.zip(ctx.remaining_accounts) {
        let mut player = Account::<PlayerState>::try_from(account)?;
        require!(
            player.run == run.key() && player.wallet == *wallet,
            PawnError::WrongPlayers
        );
        (player.x, player.y) = map.spawn(seat);
        player.exit(&crate::ID)?;
    }
    Ok(())
}
