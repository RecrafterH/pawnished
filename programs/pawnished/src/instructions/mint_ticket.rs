use anchor_lang::{prelude::*, system_program};
use anchor_spl::{
    associated_token::AssociatedToken,
    token_2022::{
        self, spl_token_2022::instruction::AuthorityType, MintTo, SetAuthority, Token2022,
    },
    token_interface::{
        spl_pod::optional_keys::OptionalNonZeroPubkey,
        spl_token_metadata_interface::state::{Field, TokenMetadata},
        token_metadata_initialize, token_metadata_update_authority, token_metadata_update_field,
        Mint, TokenAccount, TokenMetadataInitialize, TokenMetadataUpdateAuthority,
        TokenMetadataUpdateField,
    },
};

use crate::{constants::*, error::PawnError, state::*};

/// Writes out the pawn ticket for what a hero carried out of a run that
/// has been paid out: one token of a mint of its own, sent to their wallet.
/// The mint holds its name and where it was found, by whom and in which
/// run, and after this nobody can change that or make a second one. Anyone
/// may send this and pay for it: it only ever goes to the hero's wallet.
#[derive(Accounts)]
pub struct MintTicket<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut, constraint = contract.ticket_due() @ PawnError::NoTicket)]
    pub contract: Account<'info, Contract>,
    /// CHECK: only receives the ticket.
    #[account(address = contract.wallet)]
    pub wallet: UncheckedAccount<'info>,
    /// Signs for the mint until the ticket is written out.
    #[account(seeds = [BANK_SEED], bump = bank.bump)]
    pub bank: Account<'info, Bank>,
    #[account(
        init,
        payer = payer,
        seeds = [
            TICKET_SEED,
            &[contract.ticket_gear as u8],
            contract.ticket_run.as_ref(),
            contract.wallet.as_ref()
        ],
        bump,
        mint::decimals = 0,
        mint::authority = bank,
        mint::token_program = token_program,
        extensions::metadata_pointer::authority = bank,
        extensions::metadata_pointer::metadata_address = mint
    )]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        init,
        payer = payer,
        associated_token::mint = mint,
        associated_token::authority = wallet,
        associated_token::token_program = token_program
    )]
    pub ticket: Box<InterfaceAccount<'info, TokenAccount>>,
    /// Kept for as long as the ticket: what it is for, and who wears it.
    #[account(
        init,
        payer = payer,
        space = 8 + Stub::INIT_SPACE,
        seeds = [STUB_SEED, mint.key().as_ref()],
        bump
    )]
    pub stub: Box<Account<'info, Stub>>,
    /// What is left in it. Only an arm has anything to count.
    #[account(
        init,
        payer = payer,
        space = 8 + Charges::INIT_SPACE,
        seeds = [CHARGES_SEED, mint.key().as_ref()],
        bump
    )]
    pub charges: Box<Account<'info, Charges>>,
    pub token_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_mint_ticket(ctx: Context<MintTicket>) -> Result<()> {
    let contract = &mut ctx.accounts.contract;
    let run = std::mem::take(&mut contract.ticket_run);
    let gear = std::mem::take(&mut contract.ticket_gear);
    ctx.accounts.stub.mint = ctx.accounts.mint.key();
    ctx.accounts.stub.gear = gear;
    ctx.accounts.charges.left = gear.charges().0;
    let found = gear
        .found_in()
        .map(|place| ("map", place.to_string()))
        .into_iter()
        .chain([
            ("run", run.to_string()),
            ("found by", contract.wallet.to_string()),
        ])
        .collect::<Vec<_>>();

    let token_program = ctx.accounts.token_program.key();
    let mint = ctx.accounts.mint.to_account_info();
    let bank = ctx.accounts.bank.to_account_info();
    let signer: &[&[&[u8]]] = &[&[BANK_SEED, &[ctx.accounts.bank.bump]]];

    // The mint was opened without room for what is written into it now.
    let written = TokenMetadata {
        name: gear.name().to_string(),
        symbol: TICKET_SYMBOL.to_string(),
        uri: TICKET_URI.to_string(),
        additional_metadata: found
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
        ..Default::default()
    };
    let rent = Rent::get()?.minimum_balance(mint.data_len() + written.tlv_size_of()?);
    system_program::transfer(
        CpiContext::new(
            ctx.accounts.system_program.key(),
            system_program::Transfer {
                from: ctx.accounts.payer.to_account_info(),
                to: mint.clone(),
            },
        ),
        rent.saturating_sub(mint.lamports()),
    )?;

    token_metadata_initialize(
        CpiContext::new_with_signer(
            token_program,
            TokenMetadataInitialize {
                program_id: ctx.accounts.token_program.to_account_info(),
                metadata: mint.clone(),
                update_authority: bank.clone(),
                mint_authority: bank.clone(),
                mint: mint.clone(),
            },
            signer,
        ),
        written.name,
        written.symbol,
        written.uri,
    )?;
    for (key, value) in found {
        token_metadata_update_field(
            CpiContext::new_with_signer(
                token_program,
                TokenMetadataUpdateField {
                    program_id: ctx.accounts.token_program.to_account_info(),
                    metadata: mint.clone(),
                    update_authority: bank.clone(),
                },
                signer,
            ),
            Field::Key(key.to_string()),
            value,
        )?;
    }
    token_2022::mint_to(
        CpiContext::new_with_signer(
            token_program,
            MintTo {
                mint: mint.clone(),
                to: ctx.accounts.ticket.to_account_info(),
                authority: bank.clone(),
            },
            signer,
        ),
        1,
    )?;

    // There is one of it, and it says what it says, for good.
    token_2022::set_authority(
        CpiContext::new_with_signer(
            token_program,
            SetAuthority {
                current_authority: bank.clone(),
                account_or_mint: mint.clone(),
            },
            signer,
        ),
        AuthorityType::MintTokens,
        None,
    )?;
    token_metadata_update_authority(
        CpiContext::new_with_signer(
            token_program,
            TokenMetadataUpdateAuthority {
                program_id: ctx.accounts.token_program.to_account_info(),
                metadata: mint.clone(),
                current_authority: bank.clone(),
                new_authority: bank,
            },
            signer,
        ),
        OptionalNonZeroPubkey::default(),
    )
}
