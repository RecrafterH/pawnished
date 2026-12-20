use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, monsters::Monsters, state::*};

/// Brews a potion out of fragments of its colour and drinks it on the spot,
/// or drinks one brought from town where the fragments are missing. The
/// player accounts follow in seat order and are only read: the monsters catch
/// up first, as before a swing, so nobody drinks after the blow that felled them.
#[derive(Accounts)]
pub struct BrewPotion<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
}

pub fn handle_brew_potion<'info>(
    ctx: Context<'info, BrewPotion<'info>>,
    potion: Potion,
) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);

    let players = PlayerState::load_all(run, ctx.remaining_accounts)?;
    let monsters = &mut ctx.accounts.monsters;
    monsters.catch_up(run, &players, run.ticks_at(slot));

    let player = &mut ctx.accounts.player;
    player.check_present(monsters)?;
    let takes = player.hero.brew_fragments();
    let brewed = player.fragments[potion as usize] >= takes;
    require!(
        brewed || player.bottles[potion as usize] > 0,
        PawnError::NoFragments
    );
    require!(
        player.potions[potion as usize] < player.hero.max_potions(potion, run.room),
        PawnError::NoMorePotions
    );
    match potion {
        Potion::Healing => {
            let wounds = &mut monsters.damage[player.seat as usize];
            require!(*wounds > 0, PawnError::Unhurt);
            *wounds = wounds.saturating_sub(POTION_HEAL);
        }
        Potion::Haste => player.hasted_until_slot = slot + HASTE_SLOTS,
        Potion::Strength => player.strong_until_slot = slot + STRENGTH_SLOTS,
    }
    if brewed {
        player.fragments[potion as usize] -= takes;
    } else {
        player.bottles[potion as usize] -= 1;
    }
    player.potions[potion as usize] += 1;
    Ok(())
}
