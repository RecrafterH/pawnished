use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
    token_2022::{self, Token2022, TransferChecked},
    token_interface::{Mint as TicketMint, TokenAccount as TicketAccount},
};

use crate::{constants::*, error::PawnError, heller, state::*};

/// A guest signs in: all the HELLER of the wallet they played with so far
/// goes to the one they play with from now on. The guest's key signs, so
/// nobody empties a wallet that is not theirs, and the team can pay the fee.
#[derive(Accounts)]
pub struct CarryHeller<'info> {
    /// Pays the rent of the token account the move may open.
    #[account(mut)]
    pub payer: Signer<'info>,
    pub guest: Signer<'info>,
    /// CHECK: only named: the wallet the coins go to.
    pub wallet: UncheckedAccount<'info>,
    #[account(seeds = [BANK_SEED], bump = bank.bump, has_one = mint)]
    pub bank: Account<'info, Bank>,
    pub mint: Account<'info, Mint>,
    #[account(mut, token::mint = mint, token::authority = guest)]
    pub guest_heller: Account<'info, TokenAccount>,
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

pub fn handle_carry_heller(ctx: Context<CarryHeller>) -> Result<()> {
    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.guest_heller,
        &ctx.accounts.wallet_heller,
        ctx.accounts.guest.to_account_info(),
        &[],
        ctx.accounts.guest_heller.amount,
    )
}

/// And one of their pawn tickets goes with them. Not one that is on offer
/// on the Pawn Exchange, which would be sold out of the wrong wallet, and
/// not one a hero still wears in a run.
#[derive(Accounts)]
pub struct CarryTicket<'info> {
    /// Pays the rent of the token account the move opens.
    #[account(mut)]
    pub payer: Signer<'info>,
    pub guest: Signer<'info>,
    /// CHECK: only named: the wallet the ticket goes to.
    pub wallet: UncheckedAccount<'info>,
    pub mint: InterfaceAccount<'info, TicketMint>,
    /// Only this program writes stubs, so the token is a pawn ticket.
    #[account(seeds = [STUB_SEED, mint.key().as_ref()], bump)]
    pub stub: Account<'info, Stub>,
    /// CHECK: the player account of whoever wore the ticket last.
    #[account(address = stub.wearer)]
    pub wearer: UncheckedAccount<'info>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = guest,
        token::token_program = ticket_program,
        constraint = ticket.amount == 1 @ PawnError::NotYours,
        constraint = ticket.delegate.is_none() @ PawnError::OnOffer
    )]
    pub ticket: InterfaceAccount<'info, TicketAccount>,
    #[account(
        init_if_needed,
        payer = payer,
        associated_token::mint = mint,
        associated_token::authority = wallet,
        associated_token::token_program = ticket_program
    )]
    pub carried: InterfaceAccount<'info, TicketAccount>,
    pub ticket_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_carry_ticket(ctx: Context<CarryTicket>) -> Result<()> {
    let slot = Clock::get()?.slot;
    let free = ctx.accounts.stub.is_free(&ctx.accounts.wearer, slot);
    require!(free, PawnError::WornElsewhere);

    let handed_over = TransferChecked {
        from: ctx.accounts.ticket.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.carried.to_account_info(),
        authority: ctx.accounts.guest.to_account_info(),
    };
    token_2022::transfer_checked(
        CpiContext::new(ctx.accounts.ticket_program.key(), handed_over),
        1,
        0,
    )
}
