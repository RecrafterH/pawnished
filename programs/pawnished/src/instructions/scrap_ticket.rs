use anchor_lang::prelude::*;
use anchor_spl::{
    token::{Token, TokenAccount},
    token_2022::{self, Burn, Token2022},
    token_interface::{Mint as TicketMint, TokenAccount as TicketAccount},
};

use crate::{constants::*, error::PawnError, gear, heller, state::*};

/// Hands an arm with nothing left in it to the Merchant, who pays a fixed
/// price for the iron out of the vault. The ticket is burned. Its stub
/// stays, so what the wallet once carried out can still be read.
#[derive(Accounts)]
pub struct ScrapTicket<'info> {
    pub wallet: Signer<'info>,
    #[account(mut)]
    pub mint: InterfaceAccount<'info, TicketMint>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = wallet,
        token::token_program = ticket_program,
        constraint = ticket.amount == 1 @ PawnError::NotYours
    )]
    pub ticket: InterfaceAccount<'info, TicketAccount>,
    /// Only this program writes stubs, so the token is a pawn ticket.
    #[account(seeds = [STUB_SEED, mint.key().as_ref()], bump)]
    pub stub: Account<'info, Stub>,
    /// CHECK: the player account of whoever wore the ticket last.
    #[account(address = stub.wearer)]
    pub wearer: UncheckedAccount<'info>,
    /// CHECK: the record of what is left in the arm, by its address.
    #[account(seeds = [CHARGES_SEED, mint.key().as_ref()], bump)]
    pub charges: UncheckedAccount<'info>,
    #[account(seeds = [BANK_SEED], bump = bank.bump)]
    pub bank: Account<'info, Bank>,
    #[account(mut, seeds = [VAULT_SEED], bump = bank.vault_bump)]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, token::mint = bank.mint, token::authority = wallet)]
    pub wallet_heller: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub ticket_program: Program<'info, Token2022>,
}

pub fn handle_scrap_ticket(ctx: Context<ScrapTicket>) -> Result<()> {
    let stub = &ctx.accounts.stub;
    let left = gear::left_in(stub.gear, &ctx.accounts.charges)?;
    require!(left == Some(0), PawnError::NotSpent);
    // The last of it may be down in a run, and comes back if its hero
    // leaves the lobby again.
    let free = stub.is_free(&ctx.accounts.wearer, Clock::get()?.slot);
    require!(free, PawnError::WornElsewhere);

    let burned = Burn {
        mint: ctx.accounts.mint.to_account_info(),
        from: ctx.accounts.ticket.to_account_info(),
        authority: ctx.accounts.wallet.to_account_info(),
    };
    token_2022::burn(
        CpiContext::new(ctx.accounts.ticket_program.key(), burned),
        1,
    )?;
    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.vault,
        &ctx.accounts.wallet_heller,
        ctx.accounts.bank.to_account_info(),
        &[&[BANK_SEED, &[ctx.accounts.bank.bump]]],
        SCRAP_PRICE,
    )
}
