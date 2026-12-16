use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, monsters::Monsters, state::*};

/// Opens a lobby and seats its creator as host.
#[derive(Accounts)]
#[instruction(run_id: u64)]
pub struct CreateRun<'info> {
    /// Pays rent and fees. Can be the team's fee payer, so a player needs no SOL.
    #[account(mut)]
    pub payer: Signer<'info>,
    pub wallet: Signer<'info>,
    #[account(
        init,
        payer = payer,
        space = 8 + Run::INIT_SPACE,
        seeds = [RUN_SEED, wallet.key().as_ref(), &run_id.to_le_bytes()],
        bump
    )]
    pub run: Account<'info, Run>,
    #[account(
        init,
        payer = payer,
        space = 8 + Monsters::INIT_SPACE,
        seeds = [MONSTERS_SEED, run.key().as_ref()],
        bump
    )]
    pub monsters: Account<'info, Monsters>,
    #[account(
        init,
        payer = payer,
        space = 8 + PlayerState::INIT_SPACE,
        seeds = [PLAYER_SEED, run.key().as_ref(), wallet.key().as_ref()],
        bump
    )]
    pub player: Account<'info, PlayerState>,
    pub system_program: Program<'info, System>,
}

pub fn handle_create_run(
    ctx: Context<CreateRun>,
    run_id: u64,
    room: RoomSize,
    region: Region,
    purse: u64,
    hero: Hero,
) -> Result<()> {
    require!(PURSES.contains(&purse), PawnError::BadPurse);

    let wallet = ctx.accounts.wallet.key();
    let rent_payer = ctx.accounts.payer.key();
    let run_key = ctx.accounts.run.key();
    let run = &mut ctx.accounts.run;
    run.set_inner(Run {
        creator: wallet,
        run_id,
        host: wallet,
        rent_payer,
        room,
        region,
        purse,
        phase: Phase::Lobby,
        seats: [Pubkey::default(); MAX_SEATS],
        opened_at: Clock::get()?.unix_timestamp,
        started_at: 0,
        ends_at_slot: 0,
        bump: ctx.bumps.run,
    });
    let seat = run.sit(wallet)?;

    let monsters = &mut ctx.accounts.monsters;
    monsters.run = run_key;
    monsters.bump = ctx.bumps.monsters;

    let player = PlayerState::new(run_key, wallet, rent_payer, seat, hero, ctx.bumps.player);
    ctx.accounts.player.set_inner(player);
    Ok(())
}
