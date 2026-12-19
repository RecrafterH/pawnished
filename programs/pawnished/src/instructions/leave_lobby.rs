use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use crate::{constants::*, error::PawnError, heller, monsters::Monsters, state::*};

/// Gives up a seat before the run starts and takes the purse back. The last
/// one out closes the room.
#[derive(Accounts)]
pub struct LeaveLobby<'info> {
    /// The key that plays the hero, or the wallet that owns it: a wallet
    /// whose key is lost can still take its purse back.
    pub leaver: Signer<'info>,
    #[account(
        mut,
        seeds = [RUN_SEED, run.creator.as_ref(), &run.run_id.to_le_bytes()],
        bump = run.bump
    )]
    pub run: Account<'info, Run>,
    #[account(
        mut,
        seeds = [MONSTERS_SEED, run.key().as_ref()],
        bump = monsters.bump
    )]
    // On the heap: with it, the accounts would not fit this instruction's stack.
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(
        mut,
        close = player_rent,
        has_one = run,
        constraint = [player.session, player.wallet].contains(leaver.key) @ PawnError::NotYourSeat
    )]
    // On the heap as well, for the same reason.
    pub player: Box<Account<'info, PlayerState>>,
    /// CHECK: only receives the rent it paid for the player account.
    #[account(mut, address = player.rent_payer @ PawnError::WrongRentPayer)]
    pub player_rent: UncheckedAccount<'info>,
    /// CHECK: only receives the rent it paid for the run and its monsters.
    #[account(mut, address = run.rent_payer @ PawnError::WrongRentPayer)]
    pub run_rent: UncheckedAccount<'info>,
    #[account(mut, seeds = [ESCROW_SEED, run.key().as_ref()], bump = run.escrow_bump)]
    pub escrow: Account<'info, TokenAccount>,
    #[account(mut, token::mint = escrow.mint, token::authority = player.wallet)]
    pub wallet_heller: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

pub fn handle_leave_lobby(ctx: Context<LeaveLobby>) -> Result<()> {
    let seat = ctx.accounts.player.seat;
    ctx.accounts.run.stand(seat)?;

    let run = &ctx.accounts.run;
    let token_program = &ctx.accounts.token_program;
    let escrow = &ctx.accounts.escrow;
    let signer: &[&[&[u8]]] = &[&[
        RUN_SEED,
        run.creator.as_ref(),
        &run.run_id.to_le_bytes(),
        &[run.bump],
    ]];
    // The last one out takes all that is in the escrow. A coin that someone
    // dropped in on top would otherwise keep the escrow from closing.
    let last = run.humans() == 0;
    let refund = if last { escrow.amount } else { run.purse };
    heller::send(
        token_program,
        escrow,
        &ctx.accounts.wallet_heller,
        run.to_account_info(),
        signer,
        refund,
    )?;

    if last {
        let rent = ctx.accounts.run_rent.to_account_info();
        heller::close(
            token_program,
            escrow,
            rent.clone(),
            run.to_account_info(),
            signer,
        )?;
        ctx.accounts.monsters.close(rent.clone())?;
        ctx.accounts.run.close(rent)?;
    }
    Ok(())
}
