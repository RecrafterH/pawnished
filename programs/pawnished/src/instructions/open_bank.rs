use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::{constants::*, error::PawnError, program::Pawnished, state::*};

/// Ties the game to its HELLER mint and opens the vault and the faucet, both
/// empty. Done once, by whoever may upgrade the program.
#[derive(Accounts)]
pub struct OpenBank<'info> {
    #[account(mut)]
    pub team: Signer<'info>,
    #[account(constraint = program.programdata_address()? == Some(program_data.key()))]
    pub program: Program<'info, Pawnished>,
    #[account(
        constraint = program_data.upgrade_authority_address == Some(team.key()) @ PawnError::NotTheTeam
    )]
    pub program_data: Account<'info, ProgramData>,
    /// The supply is fixed and nobody can freeze an account: once the mint
    /// is tied in here, neither the team nor the program can change that.
    #[account(
        constraint = mint.decimals == HELLER_DECIMALS
            && mint.mint_authority.is_none()
            && mint.freeze_authority.is_none() @ PawnError::BadMint
    )]
    pub mint: Account<'info, Mint>,
    #[account(init, payer = team, space = 8 + Bank::INIT_SPACE, seeds = [BANK_SEED], bump)]
    pub bank: Account<'info, Bank>,
    #[account(
        init,
        payer = team,
        seeds = [VAULT_SEED],
        bump,
        token::mint = mint,
        token::authority = bank
    )]
    pub vault: Account<'info, TokenAccount>,
    #[account(
        init,
        payer = team,
        seeds = [FAUCET_SEED],
        bump,
        token::mint = mint,
        token::authority = bank
    )]
    pub faucet: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handle_open_bank(ctx: Context<OpenBank>) -> Result<()> {
    ctx.accounts.bank.set_inner(Bank {
        mint: ctx.accounts.mint.key(),
        bump: ctx.bumps.bank,
        vault_bump: ctx.bumps.vault,
        faucet_bump: ctx.bumps.faucet,
    });
    Ok(())
}
