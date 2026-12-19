use anchor_lang::{
    prelude::*,
    system_program::{self, Transfer},
};

use crate::{constants::*, state::*};

/// Gives the Pawn Exchange's record the room it has today. A record opened
/// when there were fewer kinds of ticket is shorter than that. What is in
/// it stays; the new room says no ticket of the new kinds has sold yet.
/// Anyone may send this, and it does nothing to a record that is whole.
#[derive(Accounts)]
pub struct GrowExchange<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    /// CHECK: the record at its one address. It is read as an `Exchange`
    /// again only once it is long enough.
    #[account(mut, seeds = [EXCHANGE_SEED], bump, owner = crate::ID)]
    pub exchange: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

pub fn handle_grow_exchange(ctx: Context<GrowExchange>) -> Result<()> {
    let exchange = ctx.accounts.exchange.to_account_info();
    let room = 8 + Exchange::INIT_SPACE;
    if exchange.data_len() >= room {
        return Ok(());
    }
    let short = Rent::get()?
        .minimum_balance(room)
        .saturating_sub(exchange.lamports());
    if short > 0 {
        let pay = Transfer {
            from: ctx.accounts.payer.to_account_info(),
            to: exchange.clone(),
        };
        let system = ctx.accounts.system_program.key();
        system_program::transfer(CpiContext::new(system, pay), short)?;
    }
    // The new room is zeroed: no last price.
    exchange.resize(room)?;
    Ok(())
}
