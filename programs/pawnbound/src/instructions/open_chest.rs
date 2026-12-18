use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, monsters::Monsters, state::*};

/// Opens the chest the hero stands next to. It takes a moment in which they
/// can do nothing else, and whoever opens it first has what is in it. The
/// player accounts follow in seat order and are only read: the monsters
/// catch up with the clock first, as before a swing.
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
    monsters.open_chest(player.x, player.y)?;

    // Every chest holds the same dust, so only the colour of its fragments
    // is left to these dice: see `Dice::for_kill`.
    player.dust += run.slime_drop(player.borrowed);
    let colour = monsters
        .dice
        .for_kill(slot, &player.wallet, number)
        .below(3) as usize;
    player.fragments[colour] = player.fragments[colour].saturating_add(CHEST_FRAGMENTS);
    Ok(())
}
