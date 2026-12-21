use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::{constants::*, error::PawnError, gear, heller, monsters::Monsters, state::*};

/// Pays a player out of the escrow once the run is over and back on Solana,
/// and closes their account. The Usurer takes his cut of a debtor's profit
/// first, toward their contract, which also notes a pawn ticket they have
/// earned, and the run goes on the wallet's record. Whoever did the errand
/// they took gets their toll back with it. The last one sends what
/// is left to the vault and closes the room. Anyone may send this: the
/// HELLER only ever goes to the player's own wallet, the rent to whoever
/// paid it.
#[derive(Accounts)]
pub struct ClosePlayer<'info> {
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
    // On the heap, like most of what follows: together they would not fit
    // this instruction's stack.
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, close = player_rent, has_one = run)]
    pub player: Box<Account<'info, PlayerState>>,
    #[account(
        mut,
        seeds = [CONTRACT_SEED, player.wallet.as_ref(), &[player.hero as u8]],
        bump = contract.bump
    )]
    pub contract: Box<Account<'info, Contract>>,
    #[account(mut, seeds = [RECORD_SEED, player.wallet.as_ref()], bump = record.bump)]
    pub record: Box<Account<'info, Record>>,
    /// CHECK: only receives the rent it paid for the player account.
    #[account(mut, address = player.rent_payer @ PawnError::WrongRentPayer)]
    pub player_rent: UncheckedAccount<'info>,
    /// CHECK: only receives the rent it paid for the run and its monsters.
    #[account(mut, address = run.rent_payer @ PawnError::WrongRentPayer)]
    pub run_rent: UncheckedAccount<'info>,
    #[account(mut, seeds = [ESCROW_SEED, run.key().as_ref()], bump = run.escrow_bump)]
    pub escrow: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::authority = player.wallet)]
    pub wallet_heller: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [VAULT_SEED], bump)]
    pub vault: Box<Account<'info, TokenAccount>>,
    /// The bag of the wallet that owns the hero: what they brought and
    /// did not use goes back into it.
    #[account(mut, seeds = [BAG_SEED, player.wallet.as_ref()], bump = bag.bump)]
    pub bag: Box<Account<'info, Bag>>,
    #[account(mut, address = escrow.mint)]
    pub mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
}

/// The address of the errand the player may have taken for this run is
/// named after the accounts above, whether or not there is one, so that
/// nobody can pay a player out past it. If it is back from the private
/// rollup, the note of what their wallet was last asked follows it. Then the
/// errand is closed with the player, pays if its job was done, and its job
/// goes on that note. One still out there holds the payout up until
/// `ERRAND_WAIT_SECONDS` after the lobby closed.
///
/// After a run that never began, the stub of the arm the player came with
/// and the record of its charges may be named last: what the arm gave for
/// the run goes back into it, as it does for whoever leaves a lobby.
pub fn handle_close_player<'info>(ctx: Context<'info, ClosePlayer<'info>>) -> Result<()> {
    let player = &ctx.accounts.player;
    ctx.accounts.run.dismiss(player.seat)?;

    let run = &ctx.accounts.run;
    let token_program = &ctx.accounts.token_program;
    let escrow = &mut ctx.accounts.escrow;
    let signer: &[&[&[u8]]] = &[&[
        RUN_SEED,
        run.creator.as_ref(),
        &run.run_id.to_le_bytes(),
        &[run.bump],
    ]];
    let (paid, burned) = run.payout(player, &ctx.accounts.monsters);
    // The toll of an errand done comes back out of the escrow it went into.
    let never_began = run.ends_at_slot == 0;
    let mut named = ctx.remaining_accounts;
    if never_began && player.arm_left > 0 {
        if let [rest @ .., stub, record] = named {
            if stub.owner == &crate::ID && Account::<Stub>::try_from(stub).is_ok() {
                gear::give_back(player, stub, record)?;
                named = rest;
            }
        }
    }
    let sheet = named.first().ok_or(PawnError::WrongPlayers)?;
    let seeds = [ERRAND_SEED, player.run.as_ref(), player.wallet.as_ref()];
    let (address, _) = Pubkey::find_program_address(&seeds, &crate::ID);
    require_keys_eq!(sheet.key(), address, PawnError::WrongPlayers);
    let errand = if sheet.owner == &crate::ID && !sheet.data_is_empty() {
        Some(Account::<Errand>::try_from(sheet)?)
    } else {
        if sheet.owner == &ephemeral_rollups_sdk::id() {
            let since = run.started_at.max(run.opened_at);
            let now = Clock::get()?.unix_timestamp;
            require!(
                now >= since.saturating_add(ERRAND_WAIT_SECONDS),
                PawnError::ErrandOut
            );
        }
        None
    };
    let job = errand.as_ref().and_then(|errand| errand.job);
    let refund = job.map_or(0, |job| {
        run.errand_refund(player, &ctx.accounts.monsters, job, paid)
    });
    if errand.is_some() {
        let note = named.get(1).ok_or(PawnError::WrongPlayers)?;
        let mut asked = Account::<Asked>::try_from(note)?;
        let address = Asked::address(&player.wallet, asked.bump)?;
        require_keys_eq!(asked.key(), address, PawnError::WrongPlayers);
        asked.job = job.or(asked.job);
        asked.run = run.key();
        asked.back = refund;
        asked.exit(&crate::ID)?;
    }
    let paid = paid + refund;
    let back = player.brings_back(run, &ctx.accounts.monsters);
    ctx.accounts.bag.take_back(back);
    // His cut stays in the escrow, and so reaches the vault with the rest.
    let contract = &mut ctx.accounts.contract;
    let cut = contract.cut(paid.saturating_sub(run.purse));
    contract.repaid += cut;
    // The pawn ticket for what they carried out is written from their contract.
    if player.ticket_due() {
        contract.ticket_run = run.key();
        contract.ticket_gear = player.find;
    }
    ctx.accounts
        .record
        .note(run, player, &ctx.accounts.monsters, paid - cut);
    heller::send(
        token_program,
        escrow,
        &ctx.accounts.wallet_heller,
        run.to_account_info(),
        signer,
        paid - cut,
    )?;
    heller::burn(
        token_program,
        &ctx.accounts.mint,
        escrow,
        run.to_account_info(),
        signer,
        burned,
    )?;

    if run.humans() == 0 {
        // What nobody took home: lost purses and drops that never fell.
        escrow.reload()?;
        heller::send(
            token_program,
            escrow,
            &ctx.accounts.vault,
            run.to_account_info(),
            signer,
            escrow.amount,
        )?;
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
    // Last, once the token program has been called for the last time: it
    // would not stand for lamports that moved behind its back. Whoever paid
    // for the player paid for the errand too.
    if let Some(errand) = errand {
        errand.close(ctx.accounts.player_rent.to_account_info())?;
    }
    Ok(())
}
