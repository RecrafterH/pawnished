use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use crate::{constants::*, error::PawnError, heller, state::*};

/// Pays down a debtor's contract at the Usurer's stall, out of the wallet
/// and into the vault. Any amount: what is more than they owe stays with
/// the wallet.
#[derive(Accounts)]
pub struct Repay<'info> {
    pub wallet: Signer<'info>,
    #[account(mut, has_one = wallet)]
    pub contract: Account<'info, Contract>,
    #[account(mut, token::mint = vault.mint, token::authority = wallet)]
    pub wallet_heller: Account<'info, TokenAccount>,
    #[account(mut, seeds = [VAULT_SEED], bump)]
    pub vault: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

pub fn handle_repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
    let contract = &mut ctx.accounts.contract;
    let amount = amount.min(contract.owed());
    require!(amount > 0, PawnError::NothingOwed);
    contract.repaid += amount;
    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.wallet_heller,
        &ctx.accounts.vault,
        ctx.accounts.wallet.to_account_info(),
        &[],
        amount,
    )
}
