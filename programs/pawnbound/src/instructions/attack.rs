use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, map::Map, monsters::Monsters, state::*};

/// Swings at the next tile. The player accounts follow in seat order and are
/// only read: the monsters catch up with the clock first, so a hit always
/// lands on the dungeon as it is now.
#[derive(Accounts)]
pub struct Attack<'info> {
    pub wallet: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
    #[account(mut, has_one = run, has_one = wallet)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_attack<'info>(
    ctx: Context<'info, Attack<'info>>,
    direction: Direction,
    number: u32,
) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);

    let map = Map::of(run.room);
    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let monsters = &mut ctx.accounts.monsters;
    monsters.catch_up(map, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    player.spend(monsters, number, slot, ATTACK_SLOTS)?;
    let (x, y) = direction.from(player.x, player.y);
    let target = monsters.at(x, y).ok_or(PawnError::Missed)?;
    if monsters.hit(map, &players, target, direction) {
        player.heller += run.purse * SLIME_DROP_PERCENT / 100;
    }
    Ok(())
}
