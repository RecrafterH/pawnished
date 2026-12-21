use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
    token_2022::{self, ApproveChecked, Revoke, Token2022, TransferChecked},
    token_interface::{Mint as TicketMint, TokenAccount as TicketAccount},
};

use crate::{constants::*, error::PawnError, gear, heller, state::*};

/// Offers a pawn ticket on the Pawn Exchange for a fixed price. The ticket
/// stays in the seller's wallet: the listing is only allowed to hand it to
/// whoever pays, and the seller can take that back at any time. An arm with
/// nothing left in it is not offered. Anyone may pay the rent, and gets it
/// back when the listing is gone.
#[derive(Accounts)]
pub struct ListTicket<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub seller: Signer<'info>,
    pub mint: InterfaceAccount<'info, TicketMint>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = seller,
        token::token_program = token_program,
        constraint = ticket.amount == 1 @ PawnError::NotYours
    )]
    pub ticket: InterfaceAccount<'info, TicketAccount>,
    /// Only this program writes stubs, so the token is a pawn ticket.
    #[account(seeds = [STUB_SEED, mint.key().as_ref()], bump)]
    pub stub: Account<'info, Stub>,
    /// CHECK: the record of what is left in an arm, by its address.
    #[account(seeds = [CHARGES_SEED, mint.key().as_ref()], bump)]
    pub charges: UncheckedAccount<'info>,
    #[account(
        init,
        payer = payer,
        space = 8 + Listing::INIT_SPACE,
        seeds = [LISTING_SEED, mint.key().as_ref(), seller.key().as_ref()],
        bump
    )]
    pub listing: Account<'info, Listing>,
    /// Opened by the first ticket anyone lists.
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Exchange::INIT_SPACE,
        seeds = [EXCHANGE_SEED],
        bump
    )]
    pub exchange: Account<'info, Exchange>,
    pub token_program: Program<'info, Token2022>,
    pub system_program: Program<'info, System>,
}

pub fn handle_list_ticket(ctx: Context<ListTicket>, price: u64) -> Result<()> {
    require!(price > 0, PawnError::NoPrice);
    let left = gear::left_in(ctx.accounts.stub.gear, &ctx.accounts.charges)?;
    require!(left != Some(0), PawnError::Spent);
    ctx.accounts.listing.set_inner(Listing {
        payer: ctx.accounts.payer.key(),
        seller: ctx.accounts.seller.key(),
        mint: ctx.accounts.mint.key(),
        gear: ctx.accounts.stub.gear,
        price,
        bump: ctx.bumps.listing,
    });
    let allowed = ApproveChecked {
        to: ctx.accounts.ticket.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        delegate: ctx.accounts.listing.to_account_info(),
        authority: ctx.accounts.seller.to_account_info(),
    };
    token_2022::approve_checked(
        CpiContext::new(ctx.accounts.token_program.key(), allowed),
        1,
        0,
    )
}

/// Takes a ticket off the Pawn Exchange. The say over the ticket goes back
/// to the seller if the listing still has it. A seller who has closed the
/// ticket's account since names none, and still gets the listing down.
#[derive(Accounts)]
pub struct CancelListing<'info> {
    pub seller: Signer<'info>,
    /// CHECK: gets back the rent it paid for the listing.
    #[account(mut)]
    pub payer: UncheckedAccount<'info>,
    #[account(mut, close = payer, has_one = payer, has_one = seller)]
    pub listing: Account<'info, Listing>,
    #[account(
        mut,
        token::mint = listing.mint,
        token::authority = seller,
        token::token_program = token_program
    )]
    pub ticket: Option<InterfaceAccount<'info, TicketAccount>>,
    pub token_program: Program<'info, Token2022>,
}

pub fn handle_cancel_listing(ctx: Context<CancelListing>) -> Result<()> {
    let Some(ticket) = &ctx.accounts.ticket else {
        return Ok(());
    };
    // The seller may have given the say to someone else since: that stays.
    if Option::from(ticket.delegate) != Some(ctx.accounts.listing.key()) {
        return Ok(());
    }
    let taken_back = Revoke {
        source: ticket.to_account_info(),
        authority: ctx.accounts.seller.to_account_info(),
    };
    token_2022::revoke(CpiContext::new(
        ctx.accounts.token_program.key(),
        taken_back,
    ))
}

/// Buys a listed ticket for its price in HELLER. The exchange fee is
/// burned, the rest goes to the seller, and the ticket moves to the buyer's
/// wallet. A ticket whose last wearer is still in a run waits for them.
#[derive(Accounts)]
pub struct BuyTicket<'info> {
    /// Pays the rent of the token accounts the sale opens.
    #[account(mut)]
    pub payer: Signer<'info>,
    pub buyer: Signer<'info>,
    /// CHECK: only named: the price goes to their HELLER.
    pub seller: UncheckedAccount<'info>,
    /// CHECK: gets back the rent it paid for the listing.
    #[account(mut)]
    pub listed_by: UncheckedAccount<'info>,
    #[account(
        mut,
        close = listed_by,
        constraint = listing.payer == listed_by.key(),
        has_one = seller,
        has_one = mint,
        seeds = [LISTING_SEED, mint.key().as_ref(), seller.key().as_ref()],
        bump = listing.bump
    )]
    pub listing: Box<Account<'info, Listing>>,
    pub mint: Box<InterfaceAccount<'info, TicketMint>>,
    #[account(seeds = [STUB_SEED, mint.key().as_ref()], bump)]
    pub stub: Box<Account<'info, Stub>>,
    /// CHECK: the player account of whoever wore the ticket last.
    #[account(address = stub.wearer)]
    pub wearer: UncheckedAccount<'info>,
    /// CHECK: the record of what is left in an arm, by its address.
    #[account(seeds = [CHARGES_SEED, mint.key().as_ref()], bump)]
    pub charges: UncheckedAccount<'info>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = seller,
        token::token_program = ticket_program
    )]
    pub ticket: Box<InterfaceAccount<'info, TicketAccount>>,
    #[account(
        init_if_needed,
        payer = payer,
        associated_token::mint = mint,
        associated_token::authority = buyer,
        associated_token::token_program = ticket_program
    )]
    pub bought: Box<InterfaceAccount<'info, TicketAccount>>,
    #[account(seeds = [BANK_SEED], bump = bank.bump)]
    pub bank: Box<Account<'info, Bank>>,
    #[account(mut, address = bank.mint)]
    pub heller: Box<Account<'info, Mint>>,
    #[account(mut, token::mint = heller, token::authority = buyer)]
    pub buyer_heller: Box<Account<'info, TokenAccount>>,
    #[account(
        init_if_needed,
        payer = payer,
        associated_token::mint = heller,
        associated_token::authority = seller
    )]
    pub seller_heller: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [EXCHANGE_SEED], bump)]
    pub exchange: Box<Account<'info, Exchange>>,
    pub token_program: Program<'info, Token>,
    pub ticket_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

/// `price` is what the buyer saw: a listing that was taken down and put up
/// again for more in the meantime is not bought. `left` is what they saw
/// left in an arm, and it is bought with exactly that in it or not at all.
pub fn handle_buy_ticket(ctx: Context<BuyTicket>, price: u64, left: u16) -> Result<()> {
    let listing = &ctx.accounts.listing;
    require!(listing.price == price, PawnError::PriceChanged);
    if let Some(holds) = gear::left_in(listing.gear, &ctx.accounts.charges)? {
        require!(holds > 0, PawnError::Spent);
        require!(holds == left, PawnError::NotAsShown);
    }
    let clock = Clock::get()?;
    let free = ctx.accounts.stub.is_free(&ctx.accounts.wearer, clock.slot);
    require!(free, PawnError::WornElsewhere);

    let fee = price * EXCHANGE_FEE_PERCENT / 100;
    let buyer = ctx.accounts.buyer.to_account_info();
    heller::burn(
        &ctx.accounts.token_program,
        &ctx.accounts.heller,
        &ctx.accounts.buyer_heller,
        buyer.clone(),
        &[],
        fee,
    )?;
    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.buyer_heller,
        &ctx.accounts.seller_heller,
        buyer,
        &[],
        price - fee,
    )?;

    let mint = ctx.accounts.mint.key();
    let signer: &[&[&[u8]]] = &[&[
        LISTING_SEED,
        mint.as_ref(),
        listing.seller.as_ref(),
        &[listing.bump],
    ]];
    let handed_over = TransferChecked {
        from: ctx.accounts.ticket.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.bought.to_account_info(),
        authority: listing.to_account_info(),
    };
    token_2022::transfer_checked(
        CpiContext::new_with_signer(ctx.accounts.ticket_program.key(), handed_over, signer),
        1,
        0,
    )?;

    ctx.accounts.exchange.record(Sale {
        gear: listing.gear,
        price,
        buyer: ctx.accounts.buyer.key(),
        at: clock.unix_timestamp,
    });
    Ok(())
}
