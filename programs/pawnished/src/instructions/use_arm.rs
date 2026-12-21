use anchor_lang::prelude::*;

use crate::{
    constants::*,
    dice::Dice,
    error::PawnError,
    instructions::attack::{land, strike_hero},
    map::Map,
    monsters::{Monsters, Spell, Swing},
    state::*,
};

/// Uses the arm a hero carries beside their own weapon: a bolt from a
/// crossbow, a thrust of a pike, a crack of the lash, a slam of the hammer.
/// It costs one of what the arm has left for this run whether it finds
/// anything or not. The player accounts follow in seat order, as for a
/// swing.
#[derive(Accounts)]
pub struct UseArm<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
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
    // The Brimstone Blade is not swung by itself: it rides on the hero's own blows.
    require!(arm != Gear::Blade, PawnError::RidesAlong);
    // A crack costs coin. Once the Usurer has collected, it is paid at once or not cracked.
    require!(
        arm != Gear::Lash || run.can_pay(player, monsters, LASH_PRICE),
        PawnError::Broke
    );
    let takes = player.hero.swing_slots();
    player.spend(monsters, number, slot, takes)?;
    require!(!monsters.is_reeling(player.seat), PawnError::Reeling);
    monsters.unshade(player.seat);
    // Haste is for running: this ends it like a swing.
    player.hasted_until_slot = 0;
    player.arm_left -= 1;
    let mut dice = monsters.dice.for_kill(slot, &player.wallet, number);

    if arm == Gear::Hammer {
        slam(run, monsters, &players, player, &mut dice, slot);
        return Ok(());
    }
    // What it does to a monster, to a hero, and how far it goes.
    let (swing, hit, far) = match arm {
        Gear::Crossbow => (HEAVY_BLOW, BOLT_HIT, BOLT_FAR),
        Gear::Lash => (1, LASH_HIT, LASH_FAR),
        _ => (1, player.hero.player_hit(), PIKE_FAR),
    };
    let push = if arm == Gear::Pike { PIKE_PUSH } else { 0 };
    if arm == Gear::Lash {
        run.charge(player, monsters, LASH_PRICE);
    }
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
            let before = monsters.list[monster].health;
            land(
                run, monsters, &players, player, monster, blow, &mut dice, slot,
            );
            // A crack that bites shakes loot loose and drags the monster in.
            if arm == Gear::Lash && monsters.list[monster].health < before {
                monsters.shake_loose(player, monster);
                monsters.pull(run, &players, monster, direction);
            }
            break;
        }
        if let Some(rival) = monsters.player_at(&players, at.0, at.1) {
            strike_hero(run, monsters, player, rival, hit, slot);
            break;
        }
    }
    Ok(())
}

/// The Mintmaster's Hammer comes down: every monster on the eight tiles
/// around the hero is struck, thrown a tile back and held, and one it
/// fells leaves its loot twice. A hero who stands there takes the blow too.
fn slam<'info>(
    run: &Run,
    monsters: &mut Monsters,
    players: &[Account<'info, PlayerState>],
    player: &mut PlayerState,
    dice: &mut Dice,
    slot: u64,
) {
    use Direction::*;
    // Each tile around, with the way a monster on it is thrown.
    let around = [
        (0, -1, Up),
        (1, 0, Right),
        (0, 1, Down),
        (-1, 0, Left),
        (1, -1, Right),
        (1, 1, Right),
        (-1, 1, Left),
        (-1, -1, Left),
    ];
    // The Dragon lies on more than one of them, and it is still one blow.
    let mut felt = vec![];
    for (dx, dy, away) in around {
        let (x, y) = ((player.x as i16 + dx) as u8, (player.y as i16 + dy) as u8);
        if let Some(monster) = monsters.at(x, y) {
            if felt.contains(&monster) {
                continue;
            }
            felt.push(monster);
            let blow = Swing {
                direction: away,
                power: 1,
                push: 1,
            };
            if land(run, monsters, players, player, monster, blow, dice, slot) {
                monsters.leave_loot(run, player, monster);
            } else if monsters.list[monster].health > 0 {
                monsters.cast(monster, Spell::Held, SLAM_TICKS);
            }
        } else if let Some(rival) = monsters.player_at(players, x, y) {
            strike_hero(run, monsters, player, rival, SLAM_HIT, slot);
        }
    }
}
