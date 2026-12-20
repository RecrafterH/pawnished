use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, state::*};

/// Takes a name for a wallet, for the others in a room and on the Pawn
/// Exchange to read. A name belongs to one wallet at a time, whatever the
/// case it is written in: the claim on it sits at an address made from the
/// name in small letters, and that address can be taken only once. Whoever
/// had a name before gives it up, and waits a day before the next change.
#[derive(Accounts)]
#[instruction(name: String)]
pub struct SetName<'info> {
    /// Pays the rent. Can be the team's fee payer, so a player needs no SOL.
    #[account(mut)]
    pub payer: Signer<'info>,
    pub wallet: Signer<'info>,
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Profile::INIT_SPACE,
        seeds = [PROFILE_SEED, wallet.key().as_ref()],
        bump
    )]
    pub profile: Account<'info, Profile>,
    #[account(
        init,
        payer = payer,
        space = 8 + NameClaim::INIT_SPACE,
        seeds = [NAME_SEED, name.to_ascii_lowercase().as_bytes()],
        bump
    )]
    pub claim: Account<'info, NameClaim>,
    /// The claim on the name they had, which is free again after this.
    #[account(
        mut,
        seeds = [NAME_SEED, profile.name.to_ascii_lowercase().as_bytes()],
        bump = given_up.bump
    )]
    pub given_up: Option<Account<'info, NameClaim>>,
    /// CHECK: whoever paid the rent of that claim, and gets it back.
    #[account(mut)]
    pub refund: Option<UncheckedAccount<'info>>,
    pub system_program: Program<'info, System>,
}

pub fn handle_set_name(ctx: Context<SetName>, name: String) -> Result<()> {
    let fits = (NAME_MIN as usize..=NAME_MAX as usize).contains(&name.len());
    let plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    require!(fits && plain, PawnError::BadName);

    let slot = Clock::get()?.slot;
    let profile = &mut ctx.accounts.profile;
    if !profile.name.is_empty() {
        require!(
            slot >= profile.named_at_slot + RENAME_SLOTS,
            PawnError::RenamedToday
        );
        // The old name is given up in the same breath, or it would be lost
        // to everyone.
        let (given_up, refund) = match (&ctx.accounts.given_up, &ctx.accounts.refund) {
            (Some(given_up), Some(refund)) => (given_up, refund),
            _ => return err!(PawnError::NameKept),
        };
        require_keys_eq!(given_up.payer, refund.key(), PawnError::NameKept);
        given_up.close(refund.to_account_info())?;
    }
    profile.wallet = ctx.accounts.wallet.key();
    profile.name = name;
    profile.named_at_slot = slot;
    profile.bump = ctx.bumps.profile;

    ctx.accounts.claim.set_inner(NameClaim {
        wallet: ctx.accounts.wallet.key(),
        payer: ctx.accounts.payer.key(),
        bump: ctx.bumps.claim,
    });
    Ok(())
}
