use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::PawnError,
    map::Map,
    monsters::{Monsters, Swing},
    state::*,
};

/// Swings the hero's own weapon. It lands on every monster and every other
/// hero it reaches, and fails if it reaches nobody. The player accounts
/// follow in seat order and are only read: the monsters catch up with the
/// clock first, so a hit always lands on the dungeon as it is now, and a
/// hero's wounds are kept with the monsters, not in their own account.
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
    let hero = player.hero;
    player.spend(monsters, number, slot, hero.swing_slots())?;
    // Haste is for running: a swing ends it.
    player.hasted_until_slot = 0;

    let strong = slot < player.strong_until_slot;
    let push = if hero == Hero::Mags { MALLET_PUSH } else { 1 };
    let mut dice = monsters.dice.for_kill(slot, &player.wallet, number);
    let tiles = reached(
        hero.reach(),
        map,
        (player.x, player.y),
        direction,
        |x, y| monsters.at(x, y).is_some() || monsters.player_at(&players, x, y).is_some(),
    );
    let mut struck = false;
    // The farthest first: a monster thrown back must not land in the way of
    // the same swing and be hit twice.
    for (x, y) in tiles.into_iter().rev() {
        if let Some(monster) = monsters.at(x, y) {
            struck = true;
            // Kestrel's blades find the back of a monster that looks elsewhere.
            let unseen = hero == Hero::Kestrel && monsters.looks_away(monster, direction);
            let swing = Swing {
                direction,
                power: if strong || unseen { HEAVY_BLOW } else { 1 },
                push,
            };
            let blow = monsters.hit(run, &players, monster, swing, &mut dice);
            player.dust += run.mintmaster_drop(player.borrowed) * blow.knocked as u64;
            if let Some(potion) = blow.fragment {
                let held = &mut player.fragments[potion as usize];
                *held = held.saturating_add(1);
            }
            if blow.pays {
                player.dust += monsters.leave_dust(run, player.borrowed);
                // Now and then a kill gives a hurt hero half a heart back.
                let wounds = &mut monsters.damage[player.seat as usize];
                let due = *wounds > 0 && slot >= player.next_heart_slot;
                if due && dice.below(HEART_ONE_IN) == 0 {
                    *wounds = wounds.saturating_sub(HEART_HEAL);
                    player.next_heart_slot = slot + HEART_SLOTS;
                }
            }
        } else if let Some(rival) = monsters.player_at(&players, x, y) {
            struck = true;
            if monsters.strike(
                rival.seat,
                player.seat,
                hero.player_hit(),
                run.ticks_at(slot),
            ) {
                player.heller += run.spoils(rival, monsters);
            }
        }
    }
    require!(struck, PawnError::Missed);
    Ok(())
}

/// The tiles a swing reaches, nearest first. `taken` says whether a monster
/// or a hero stands on a tile.
fn reached(
    reach: Reach,
    map: &Map,
    from: (u8, u8),
    direction: Direction,
    taken: impl Fn(u8, u8) -> bool,
) -> Vec<(u8, u8)> {
    let front = direction.from(from.0, from.1);
    // Nothing reaches through a wall.
    if map.is_wall(front.0, front.1) {
        return vec![];
    }
    match reach {
        Reach::Front => vec![front],
        Reach::Sweep => {
            let [left, right] = direction.sides();
            vec![
                front,
                left.from(front.0, front.1),
                right.from(front.0, front.1),
            ]
        }
        Reach::Line => {
            let mut tiles = vec![front];
            for _ in 1..LINE_REACH {
                let (x, y) = *tiles.last().unwrap();
                let next = direction.from(x, y);
                if map.is_wall(next.0, next.1) {
                    break;
                }
                tiles.push(next);
            }
            tiles
        }
        Reach::Thrown => {
            let mut at = front;
            for far in 1..=THROW_FAR {
                if taken(at.0, at.1) {
                    // What stands too close is in the way of the throw.
                    return if far >= THROW_NEAR { vec![at] } else { vec![] };
                }
                let next = direction.from(at.0, at.1);
                if far == THROW_FAR || map.is_wall(next.0, next.1) {
                    break;
                }
                at = next;
            }
            vec![]
        }
    }
}
