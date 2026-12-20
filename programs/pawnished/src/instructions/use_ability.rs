use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::PawnError,
    instructions::attack::land,
    map::Map,
    monsters::{Lure, Monsters, Spell, Swing},
    state::*,
};

/// Uses the hero's ability, toward the way they face. It takes the time of
/// a swing and then rests for a few seconds. The player accounts follow in
/// seat order and are only read, as for a swing.
#[derive(Accounts)]
pub struct UseAbility<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_use_ability<'info>(
    ctx: Context<'info, UseAbility<'info>>,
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
    monsters.unshade(player.seat);
    require!(slot >= player.ability_slot, PawnError::AbilityResting);
    player.ability_slot = slot + hero.ability_slots();

    let mut dice = monsters.dice.for_kill(slot, &player.wallet, number);
    let from = (player.x, player.y);
    // An ability never hits harder than a plain swing.
    let blow = |direction, push| Swing {
        direction,
        power: 1,
        push,
    };
    // The tiles ahead in a line, as far as the wall lets them go.
    let ahead = |reach: u8| {
        let mut tiles = vec![];
        let mut at = from;
        for _ in 0..reach {
            at = direction.from(at.0, at.1);
            if map.is_wall(at.0, at.1) {
                break;
            }
            tiles.push(at);
        }
        tiles
    };

    match hero {
        // The shield goes up, and what stands in front of it is thrown back.
        Hero::Garrick => {
            monsters.guard(player.seat);
            let (x, y) = direction.from(from.0, from.1);
            if let Some(i) = monsters.at(x, y) {
                let bash = blow(direction, BASH_PUSH);
                land(run, monsters, &players, player, i, bash, &mut dice, slot);
            }
        }
        // Two tiles in one go, and nothing catches her on the way.
        Hero::Wren => {
            monsters.guard(player.seat);
            (player.x, player.y) = monsters.dash(map, from, direction, DASH_TILES);
        }
        // The bomb bursts on the first monster in its way, or where it
        // comes down, over every tile around that one.
        Hero::Oswin => {
            let flight = ahead(FROST_FAR);
            let hit = flight.iter().find(|&&(x, y)| monsters.at(x, y).is_some());
            let centre = *hit.or(flight.last()).ok_or(PawnError::Blocked)?;
            for i in monsters.within(centre, 2) {
                let monster = monsters.list[i];
                let near = monster
                    .x
                    .abs_diff(centre.0)
                    .max(monster.y.abs_diff(centre.1))
                    <= 1;
                if near {
                    let frost = blow(direction, 0);
                    land(run, monsters, &players, player, i, frost, &mut dice, slot);
                    monsters.cast(i, Spell::Slowed, FROST_TICKS);
                }
            }
        }
        // The floor splits ahead of him, under everything that stands there.
        Hero::Brannoc => {
            let mut under: Vec<_> = ahead(CRACK_REACH)
                .into_iter()
                .filter_map(|(x, y)| monsters.at(x, y))
                .collect();
            // The Dragon lies on more than one of its tiles.
            under.dedup();
            for i in under {
                let crack = blow(direction, 0);
                land(run, monsters, &players, player, i, crack, &mut dice, slot);
            }
        }
        // The vines take the first monster in her line and hold it.
        Hero::Sylvae => {
            let reach = ahead(SNARE_REACH);
            let caught = reach.iter().find_map(|&(x, y)| monsters.at(x, y));
            monsters.cast(caught.ok_or(PawnError::Missed)?, Spell::Held, SNARE_TICKS);
        }
        // She is behind the nearest monster she could walk around, and
        // strikes it in the back. With none near she only dashes.
        Hero::Kestrel => {
            let open = monsters.walkable(map, from, SHADOW_STEPS);
            let behind = |i: usize| {
                let monster = monsters.list[i];
                let back = monster.facing.opposite();
                let mut tile = back.from(monster.x, monster.y);
                // The Dragon's back is a tile further off.
                if monster.covers(tile.0, tile.1) {
                    tile = back.from(tile.0, tile.1);
                }
                let gap = monster.x.abs_diff(from.0) + monster.y.abs_diff(from.1);
                open.contains(&tile).then_some((gap, i, tile))
            };
            let near = monsters.within(from, SHADOW_SIGHT);
            match near.into_iter().filter_map(behind).min() {
                Some((_, i, tile)) => {
                    (player.x, player.y) = tile;
                    let stab = blow(monsters.list[i].facing, 0);
                    land(run, monsters, &players, player, i, stab, &mut dice, slot);
                }
                None => (player.x, player.y) = monsters.dash(map, from, direction, DASH_TILES),
            }
        }
        // Every monster that hears the pipes runs.
        Hero::Pell => {
            for i in monsters.within(from, PANIC_REACH) {
                monsters.cast(i, Spell::Scared, PANIC_TICKS);
            }
        }
        // The purse lands as far ahead as there is room, and the monsters
        // near it go for it.
        Hero::Mags => {
            let (x, y) = monsters.dash(map, from, direction, PURSE_FAR);
            require!((x, y) != from, PawnError::Blocked);
            monsters.lure = Lure {
                x,
                y,
                until: monsters.ticks + PURSE_TICKS,
            };
        }
    }
    Ok(())
}
