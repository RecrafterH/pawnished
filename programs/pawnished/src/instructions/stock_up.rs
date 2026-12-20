use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use crate::{constants::*, error::PawnError, heller, state::*};

/// Buys potions and wares from the Merchant in town, out of the wallet and
/// into the vault. They go into the wallet's bag, and from there into its
/// next runs.
#[derive(Accounts)]
pub struct StockUp<'info> {
    /// Pays rent and fees. Can be the team's fee payer, so a player needs no SOL.
    #[account(mut)]
    pub payer: Signer<'info>,
    pub wallet: Signer<'info>,
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Bag::INIT_SPACE,
        seeds = [BAG_SEED, wallet.key().as_ref()],
        bump
    )]
    pub bag: Account<'info, Bag>,
    #[account(mut, token::mint = vault.mint, token::authority = wallet)]
    pub wallet_heller: Account<'info, TokenAccount>,
    #[account(mut, seeds = [VAULT_SEED], bump)]
    pub vault: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handle_stock_up(ctx: Context<StockUp>, potions: [u8; 3], wares: [u8; 4]) -> Result<()> {
    let bag = &mut ctx.accounts.bag;
    bag.wallet = ctx.accounts.wallet.key();
    bag.bump = ctx.bumps.bag;

    let mut price = 0;
    for (held, more) in bag.potions.iter_mut().zip(potions) {
        *held = held.checked_add(more).ok_or(PawnError::BagFull)?;
        require!(*held <= BAG_MOST, PawnError::BagFull);
        price += more as u64 * TOWN_POTION_PRICE;
    }
    for (i, more) in wares.into_iter().enumerate() {
        let held = &mut bag.wares[i];
        *held = held.checked_add(more).ok_or(PawnError::BagFull)?;
        require!(*held <= BAG_MOST, PawnError::BagFull);
        price += more as u64 * TOWN_WARE_PRICE[i];
    }
    require!(price > 0, PawnError::NothingBought);
    heller::send(
        &ctx.accounts.token_program,
        &ctx.accounts.wallet_heller,
        &ctx.accounts.vault,
        ctx.accounts.wallet.to_account_info(),
        &[],
        price,
    )
}
