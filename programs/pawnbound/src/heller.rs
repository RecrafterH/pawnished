//! The HELLER a run moves on Solana. Inside a run coins are only numbers;
//! these are the token transfers around it.

use anchor_lang::prelude::*;
use anchor_spl::token::{self, Burn, CloseAccount, Mint, Token, TokenAccount, Transfer};

/// Moves HELLER between two accounts. `seeds` sign for an authority that is
/// one of the program's own addresses and stay empty for a wallet.
pub fn send<'info>(
    token_program: &Program<'info, Token>,
    from: &Account<'info, TokenAccount>,
    to: &Account<'info, TokenAccount>,
    authority: AccountInfo<'info>,
    seeds: &[&[&[u8]]],
    amount: u64,
) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let accounts = Transfer {
        from: from.to_account_info(),
        to: to.to_account_info(),
        authority,
    };
    token::transfer(
        CpiContext::new_with_signer(token_program.key(), accounts, seeds),
        amount,
    )
}

/// Destroys HELLER for good.
pub fn burn<'info>(
    token_program: &Program<'info, Token>,
    mint: &Account<'info, Mint>,
    from: &Account<'info, TokenAccount>,
    authority: AccountInfo<'info>,
    seeds: &[&[&[u8]]],
    amount: u64,
) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let accounts = Burn {
        mint: mint.to_account_info(),
        from: from.to_account_info(),
        authority,
    };
    token::burn(
        CpiContext::new_with_signer(token_program.key(), accounts, seeds),
        amount,
    )
}

/// Closes an emptied token account and returns its rent.
pub fn close<'info>(
    token_program: &Program<'info, Token>,
    account: &Account<'info, TokenAccount>,
    rent_to: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    seeds: &[&[&[u8]]],
) -> Result<()> {
    let accounts = CloseAccount {
        account: account.to_account_info(),
        destination: rent_to,
        authority,
    };
    token::close_account(CpiContext::new_with_signer(
        token_program.key(),
        accounts,
        seeds,
    ))
}
