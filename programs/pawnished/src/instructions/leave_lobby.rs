use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use crate::{constants::*, error::PawnError, gear, heller, monsters::Monsters, state::*};

/// Gives up a seat before the run starts and takes the purse back. The last
/// one out closes the room. Whoever brought an arm names its stub and the
/// record of its charges after the accounts, and what they took of it for
/// this run goes back in.
///
/// A lobby that has been walked away from may be emptied by anyone: the
/// purse still only goes back to the player's own wallet, and the rent to
/// whoever paid it.
#[derive(Accounts)]
pub struct LeaveLobby<'info> {
    /// The key that plays the hero, or the wallet that owns it: a wallet
    /// whose key is lost can still take its purse back. Anyone, once the
    /// lobby has been abandoned.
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
    #[account(mut, close = player_rent, has_one = run)]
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
    /// The bag of the wallet that owns the hero: what they brought and
    /// did not use goes back into it.
    #[account(mut, seeds = [BAG_SEED, player.wallet.as_ref()], bump = bag.bump)]
    pub bag: Box<Account<'info, Bag>>,
    pub token_program: Program<'info, Token>,
}

pub fn handle_leave_lobby<'info>(ctx: Context<'info, LeaveLobby<'info>>) -> Result<()> {
    let player = &ctx.accounts.player;
    let own = [player.session, player.wallet].contains(ctx.accounts.leaver.key);
    let since = ctx.accounts.run.opened_at;
    let abandoned = Clock::get()?.unix_timestamp >= since.saturating_add(LOBBY_ABANDONED_SECONDS);
    require!(own || abandoned, PawnError::NotYourSeat);

    let seat = player.seat;
    ctx.accounts.run.stand(seat)?;

    // Nothing was used in a lobby: all they packed goes back.
    let packed = (ctx.accounts.player.bottles, ctx.accounts.player.packed);
    ctx.accounts.bag.take_back(packed);

    if ctx.accounts.player.arm_left > 0 {
        let [stub, record] = ctx.remaining_accounts else {
            return err!(PawnError::NotYours);
        };
        gear::give_back(&ctx.accounts.player, stub, record)?;
    }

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
