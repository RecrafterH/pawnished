use anchor_lang::prelude::*;

use crate::{error::PawnError, map::Map, market::GOODS, monsters::Monsters, state::*};

/// Out through the gate. The Tollkeeper buys whatever is left in the
/// pouch, below the Merchant's price. Then the debt and the toll are due on
/// the spot, out of what the hero carries. The toll is never more than they
/// made below, so it is only a debt that can keep someone inside.
/// Like a step, it writes only the leaver's own account; the HELLER moves
/// when the run is settled on Solana. The monsters have to be level with
/// the clock, so nobody slips out ahead of a blow that was already due.
#[derive(Accounts)]
pub struct LeaveRun<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

/// `min_home` is the least the player is willing to take home. The toll
/// falls until time is up, but the prices move and a debt doubles from one
/// slot to the next, and a transaction that arrives just after that should
/// not go through.
pub fn handle_leave_run(ctx: Context<LeaveRun>, min_home: u64) -> Result<()> {
    let run = &ctx.accounts.run;
    let player = &mut ctx.accounts.player;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    let monsters = &ctx.accounts.monsters;
    require!(monsters.ticks == run.ticks_at(slot), PawnError::TicksBehind);
    player.check_present(monsters)?;
    require!(slot >= run.gate_opens_at_slot(), PawnError::GateClosed);
    require!(
        Map::of(run).at_gate(player.x, player.y),
        PawnError::NotAtGate
    );

    player.gate_sale = run.gate_sale(&player.loot, monsters, slot);
    player.heller += player.gate_sale;
    player.loot = [0; GOODS];
    let owed = run.debt(player, monsters, slot) + run.toll_of(player, monsters, slot);
    let home = run
        .carried(player, monsters)
        .checked_sub(owed)
        .ok_or(PawnError::CannotPay)?;
    require!(home >= min_home, PawnError::WorseDeal);
    player.left_at_slot = slot;
    Ok(())
}
