use anchor_lang::prelude::*;

use crate::{
    constants::*,
    dice::Dice,
    error::PawnError,
    map::Map,
    market::Good,
    monsters::{Kind, Monsters, Swing},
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
    pub monsters: Box<Account<'info, Monsters>>,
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

    let map = Map::of(run);
    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let monsters = &mut ctx.accounts.monsters;
    monsters.catch_up(run, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    let hero = player.hero;
    player.spend(monsters, number, slot, hero.swing_slots())?;
    require!(!monsters.is_reeling(player.seat), PawnError::Reeling);
    monsters.unshade(player.seat);
    // Haste is for running: a swing ends it.
    player.hasted_until_slot = 0;

    let strong = slot < player.strong_until_slot;
    // The Brimstone Blade rides on the hero's own blows while it lasts, and
    // while they can pay for them: a hero with nothing left swings bare.
    let blade = player.has_blade() && run.can_pay(player, monsters, BLADE_PRICE);
    let (keener, harder) = match blade {
        true => (BLADE_POWER, BLADE_HIT),
        false => (0, 0),
    };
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
    // The Dragon fills more than one tile of a wide swing, and it is still
    // one blow.
    let mut felt = vec![];
    // The farthest first: a monster thrown back must not land in the way of
    // the same swing and be hit twice.
    for (x, y) in tiles.into_iter().rev() {
        if let Some(monster) = monsters.at(x, y) {
            struck = true;
            if felt.contains(&monster) {
                continue;
            }
            felt.push(monster);
            // Kestrel's blades find the back of a monster that looks elsewhere.
            let unseen = hero == Hero::Kestrel && monsters.looks_away(monster, direction);
            let swing = Swing {
                direction,
                power: keener + if strong || unseen { HEAVY_BLOW } else { 1 },
                push,
            };
            land(
                run, monsters, &players, player, monster, swing, &mut dice, slot,
            );
        } else if let Some(rival) = monsters.player_at(&players, x, y) {
            struck = true;
            let hit = hero.player_hit() + harder;
            strike_hero(run, monsters, player, rival, hit, slot);
        }
    }
    require!(struck, PawnError::Missed);
    if blade {
        player.arm_left -= 1;
        run.charge(player, monsters, BLADE_PRICE);
    }
    Ok(())
}

/// A hero's blow on another, by weapon or by arm. Garrick's shield is the
/// one thing that stops it. Whoever fells a hero takes their spoils and
/// the bounty on their head.
pub fn strike_hero(
    run: &Run,
    monsters: &mut Monsters,
    player: &mut PlayerState,
    rival: &PlayerState,
    hit: u16,
    slot: u64,
) {
    let blocked = rival.hero == Hero::Garrick && monsters.is_guarded(rival.seat);
    let tick = run.ticks_at(slot);
    if !blocked && monsters.strike(rival.seat, player.seat, hit, tick) {
        player.deeds.rivals = player.deeds.rivals.saturating_add(1);
        let bounty = std::mem::take(&mut monsters.bounties[rival.seat as usize]);
        player.heller += run.spoils(rival, monsters) + bounty;
    }
}

/// A hero's blow on monster `i`, by weapon or by ability, and what it leaves
/// them: the dust the Mintmaster sheds, a fragment, and for a kill its loot
/// and now and then half a heart back. It answers whether it was a kill
/// that left loot.
#[allow(clippy::too_many_arguments)]
pub fn land(
    run: &Run,
    monsters: &mut Monsters,
    players: &[Account<PlayerState>],
    player: &mut PlayerState,
    i: usize,
    swing: Swing,
    dice: &mut Dice,
    slot: u64,
) -> bool {
    let kind = monsters.list[i].kind;
    let blow = monsters.hit(run, players, i, swing, dice);
    let deeds = &mut player.deeds;
    if blow.killed && kind == Kind::Bot {
        deeds.rivals = deeds.rivals.saturating_add(1);
    } else if blow.pays {
        deeds.kills = deeds.kills.saturating_add(1);
        deeds.fliers = deeds
            .fliers
            .saturating_add((kind.good() == Good::Feather) as u8);
    }
    deeds.master |= blow.killed && blow.knocked > 0;
    player.loot[Good::Dust as usize] += run.master_drop(player.borrowed) * blow.knocked as u64;
    // Only a blow at the dungeon's master knocks anything off, and the
    // last one leaves what he had to whoever struck it.
    if blow.killed && blow.knocked > 0 {
        player.take_up(monsters.leaves);
    }
    if let Some(potion) = blow.fragment {
        let held = &mut player.fragments[potion as usize];
        *held = held.saturating_add(1);
    }
    if blow.pays {
        monsters.leave_loot(run, player, i);
        let wounds = &mut monsters.damage[player.seat as usize];
        let due = *wounds > 0 && slot >= player.next_heart_slot;
        if due && dice.below(HEART_ONE_IN) == 0 {
            *wounds = wounds.saturating_sub(HEART_HEAL);
            player.next_heart_slot = slot + HEART_SLOTS;
        }
    }
    blow.pays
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
