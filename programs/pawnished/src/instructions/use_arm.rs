use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::PawnError,
    instructions::attack::land,
    map::Map,
    monsters::{Monsters, Swing},
    state::*,
};

/// Uses the arm a hero carries beside their own weapon: a bolt from a
/// crossbow, a thrust of a pike. It costs one of what the arm has left for
/// this run whether it finds anything or not. The player accounts follow in
/// seat order, as for a swing.
#[derive(Accounts)]
pub struct UseArm<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_use_arm<'info>(
    ctx: Context<'info, UseArm<'info>>,
    direction: Direction,
    number: u32,
) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);

    let map = Map::of(run);
    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let monsters = &mut ctx.accounts.monsters;
    monsters.catch_up(run, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    let arm = player.worn[2];
    require!(player.arm_left > 0, PawnError::NoArm);
    let takes = player.hero.swing_slots();
    player.spend(monsters, number, slot, takes)?;
    require!(!monsters.is_reeling(player.seat), PawnError::Reeling);
    monsters.unshade(player.seat);
    // Haste is for running: this ends it like a swing.
    player.hasted_until_slot = 0;
    player.arm_left -= 1;

    // What it does to a monster, to a hero, and how far it goes.
    let (swing, hit, far) = match arm {
        Gear::Crossbow => (HEAVY_BLOW, BOLT_HIT, BOLT_FAR),
        _ => (1, player.hero.player_hit(), PIKE_FAR),
    };
    let push = if arm == Gear::Pike { PIKE_PUSH } else { 0 };
    let mut dice = monsters.dice.for_kill(slot, &player.wallet, number);
    // It stops at a wall and at the first thing in its way.
    let mut at = (player.x, player.y);
    for _ in 0..far {
        at = direction.from(at.0, at.1);
        if map.is_wall(at.0, at.1) {
            break;
        }
        if let Some(monster) = monsters.at(at.0, at.1) {
            let blow = Swing {
                direction,
                power: swing,
                push,
            };
            land(
                run, monsters, &players, player, monster, blow, &mut dice, slot,
            );
            break;
        }
        if let Some(rival) = monsters.player_at(&players, at.0, at.1) {
            // Garrick's shield stops this like any hero's blow.
            let blocked = rival.hero == Hero::Garrick && monsters.is_guarded(rival.seat);
            let tick = run.ticks_at(slot);
            if !blocked && monsters.strike(rival.seat, player.seat, hit, tick) {
                let bounty = std::mem::take(&mut monsters.bounties[rival.seat as usize]);
                player.heller += run.spoils(rival, monsters) + bounty;
            }
            break;
        }
    }
    Ok(())
}
