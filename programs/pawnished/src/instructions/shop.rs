use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::PawnError,
    instructions::attack::land,
    map::Map,
    monsters::{Monsters, Swing},
    state::*,
};

/// Buys one of the Merchant's wares at his stall, out of what the hero
/// carries. No HELLER moves: the price stays in the run's escrow and goes
/// to the vault with the rest when the run is settled.
#[derive(Accounts)]
pub struct BuyWare<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_buy_ware(ctx: Context<BuyWare>, ware: Ware) -> Result<()> {
    let run = &ctx.accounts.run;
    let monsters = &mut ctx.accounts.monsters;
    let player = &mut ctx.accounts.player;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    player.check_present(monsters)?;
    require!(
        Map::of(run).at_merchant(player.x, player.y),
        PawnError::NoMerchant
    );
    let held = &mut player.wares[ware as usize];
    require!(*held < WARE_CARRY[ware as usize], PawnError::HandsFull);
    *held += 1;

    // What is owed to the Usurer is not theirs to spend.
    let free = run
        .carried(player, monsters)
        .saturating_sub(run.debt(player, monsters, slot));
    require!(run.price(ware) <= free, PawnError::TooDear);
    player.spent += run.price(ware);
    if ware == Ware::Writ {
        monsters.writs[player.seat as usize] = true;
    }
    Ok(())
}

/// Throws a fire flask the way the hero faces, or drinks a shade draught.
/// It takes the time of a swing. The player accounts follow in seat order
/// and are only read, as for a swing.
#[derive(Accounts)]
pub struct UseWare<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_use_ware<'info>(
    ctx: Context<'info, UseWare<'info>>,
    ware: Ware,
    direction: Direction,
    number: u32,
) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    require!(
        matches!(ware, Ware::Flask | Ware::Shade),
        PawnError::NotUsed
    );

    let map = Map::of(run);
    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let monsters = &mut ctx.accounts.monsters;
    monsters.catch_up(run, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    let takes = player.hero.swing_slots();
    player.spend(monsters, number, slot, takes)?;
    let held = &mut player.wares[ware as usize];
    *held = held.checked_sub(1).ok_or(PawnError::NoWare)?;

    if ware == Ware::Shade {
        monsters.shade(player.seat);
        return Ok(());
    }

    // The flask bursts on the first monster in its way, or where it comes
    // down. That one burns; what stands on the eight tiles around is singed.
    monsters.unshade(player.seat);
    let mut at = (player.x, player.y);
    let mut centre = None;
    for _ in 0..FLASK_FAR {
        at = direction.from(at.0, at.1);
        if map.is_wall(at.0, at.1) {
            break;
        }
        centre = Some(at);
        if monsters.at(at.0, at.1).is_some() {
            break;
        }
    }
    let centre = centre.ok_or(PawnError::Blocked)?;
    let mut dice = monsters.dice.for_kill(slot, &player.wallet, number);
    for i in monsters.within(centre, 2) {
        let monster = monsters.list[i];
        let gap = (monster.x.abs_diff(centre.0)).max(monster.y.abs_diff(centre.1));
        if gap > 1 {
            continue;
        }
        let fire = Swing {
            direction,
            power: if gap == 0 { FLASK_POWER } else { 1 },
            push: 0,
        };
        land(run, monsters, &players, player, i, fire, &mut dice, slot);
    }
    Ok(())
}
