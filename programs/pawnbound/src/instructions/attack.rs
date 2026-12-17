use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, map::Map, monsters::Monsters, state::*};

/// Swings at the next tile, at a monster or at another hero. The player
/// accounts follow in seat order and are only read: the monsters catch up
/// with the clock first, so a hit always lands on the dungeon as it is now,
/// and a hero's wounds are kept with the monsters, not in their own account.
#[derive(Accounts)]
pub struct Attack<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
    #[account(mut, has_one = run, has_one = session)]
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
    monsters.catch_up(run, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    player.spend(monsters, number, slot, ATTACK_SLOTS)?;
    // Haste is for running: a swing ends it.
    player.hasted_until_slot = 0;
    let (x, y) = direction.from(player.x, player.y);
    if let Some(slime) = monsters.at(x, y) {
        let power = if slot < player.strong_until_slot {
            2
        } else {
            1
        };
        let mut dice = monsters.dice.for_kill(slot, &player.wallet, number);
        let blow = monsters.hit(map, &players, slime, direction, power, &mut dice);
        if let Some(potion) = blow.fragment {
            let held = &mut player.fragments[potion as usize];
            *held = held.saturating_add(1);
        }
        if blow.killed {
            player.dust += monsters.leave_dust(run, player.borrowed);
            // Now and then a kill gives a hurt hero half a heart back.
            let wounds = &mut monsters.damage[player.seat as usize];
            let due = *wounds > 0 && slot >= player.next_heart_slot;
            if due && dice.below(HEART_ONE_IN) == 0 {
                *wounds = wounds.saturating_sub(HEART_HEAL);
                player.next_heart_slot = slot + HEART_SLOTS;
            }
        }
        return Ok(());
    }
    let rival = players
        .iter()
        .find(|p| (p.x, p.y) == (x, y) && !monsters.is_out(p))
        .ok_or(PawnError::Missed)?;
    if monsters.strike(rival.seat, player.seat, run.ticks_at(slot)) {
        player.heller += run.spoils(rival, monsters);
    }
    Ok(())
}
