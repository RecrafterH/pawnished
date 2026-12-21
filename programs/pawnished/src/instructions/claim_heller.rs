use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};

use crate::{constants::*, error::PawnError, heller, state::*};

/// The faucet: fills up a wallet that is too poor for a run. A wallet may
/// come back to it as often as it runs dry, so that nobody testing the game
/// is ever locked out. How often anyone is served is the payer service's to
/// limit: only the house pays for a claim.
#[derive(Accounts)]
pub struct ClaimHeller<'info> {
    /// Pays rent and fees: the team's fee payer, so a player needs no SOL.
    #[account(mut, address = HOUSE @ PawnError::NotTheHouse)]
    pub payer: Signer<'info>,
    /// CHECK: whoever the coins are for. Nothing is taken from them, so they
    /// need not sign.
    pub wallet: UncheckedAccount<'info>,
    #[account(seeds = [BANK_SEED], bump = bank.bump, has_one = mint)]
    pub bank: Account<'info, Bank>,
    pub mint: Account<'info, Mint>,
    #[account(mut, seeds = [FAUCET_SEED], bump = bank.faucet_bump)]
    pub faucet: Account<'info, TokenAccount>,
    #[account(
        init_if_needed,
        payer = payer,
        associated_token::mint = mint,
        associated_token::authority = wallet
    )]
    pub wallet_heller: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_claim_heller(ctx: Context<ClaimHeller>) -> Result<()> {
    let held = ctx.accounts.wallet_heller.amount;
    require!(held < FAUCET_FLOOR, PawnError::NotInNeed);
    let gift = FAUCET_HELLER - held;
    require!(ctx.accounts.faucet.amount >= gift, PawnError::FaucetEmpty);

    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.faucet,
        &ctx.accounts.wallet_heller,
        ctx.accounts.bank.to_account_info(),
        &[&[BANK_SEED, &[ctx.accounts.bank.bump]]],
        gift,
    )
}
