use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, monsters::Monsters, state::*};

/// Sets to work on the chest the hero stands next to. Its lock takes a
/// moment in which they can do nothing else, and `loot_chest` then takes
/// what is in it. The player accounts follow in seat order and are only
/// read: the monsters catch up with the clock first, as before a swing.
#[derive(Accounts)]
pub struct OpenChest<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_open_chest<'info>(ctx: Context<'info, OpenChest<'info>>, number: u32) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);

    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let monsters = &mut ctx.accounts.monsters;
    monsters.catch_up(run, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    player.spend(monsters, number, slot, CHEST_SLOTS)?;
    monsters.unshade(player.seat);
    monsters.shut_chest(player.x, player.y)?;
    player.chest_slot = slot + CHEST_SLOTS;
    player.chest_wounds = monsters.damage[player.seat as usize];
    Ok(())
}

/// Takes what is in the chest once its lock has given. A blow taken in
/// the meantime has broken the hero's hold, and whoever was quicker at the
/// same chest has it. The accounts are those of `open_chest`.
pub fn handle_loot_chest<'info>(ctx: Context<'info, OpenChest<'info>>) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);

    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let monsters = &mut ctx.accounts.monsters;
    monsters.catch_up(run, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    player.check_present(monsters)?;
    require!(player.chest_slot != 0, PawnError::NotOpening);
    require!(slot + EARLY_SLOTS >= player.chest_slot, PawnError::TooSoon);
    let unhurt = monsters.damage[player.seat as usize] <= player.chest_wounds;
    require!(unhurt, PawnError::Interrupted);
    monsters.shut_chest(player.x, player.y)?.open = true;
    let found = monsters.take_find(player.find);
    if found != Gear::None {
        player.find = found;
        // An arm is taken in hand where it is found, if the hand is free.
        let (_, a_run) = found.charges();
        if a_run > 0 && player.worn[2] == Gear::None {
            player.worn[2] = found;
            player.arm_left = a_run;
        }
    }

    // Every chest holds the same dust, so only the colour of its fragments
    // is left to these dice: see `Dice::for_kill`.
    player.dust += run.slime_drop(player.borrowed);
    let colour = monsters
        .dice
        .for_kill(slot, &player.wallet, player.last_action)
        .below(3) as usize;
    player.fragments[colour] = player.fragments[colour].saturating_add(CHEST_FRAGMENTS);
    player.chest_slot = 0;
    Ok(())
}
