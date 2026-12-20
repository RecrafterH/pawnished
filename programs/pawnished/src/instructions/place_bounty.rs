use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, monsters::Monsters, state::*};

/// Puts a bounty on another hero's head, for whoever strikes them down. It
/// comes out of what the hero carries. One who fell to another's blade may
/// still put one on that hero, once, out of what they kept. No HELLER
/// moves: a bounty nobody collects stays in the run's escrow and returns to
/// the vault.
///
/// Bounties are between heroes. A bot has no account to name here, so
/// nothing can be put on its head. One that fells a hunted hero collects
/// nothing, as no monster does, and nobody is avenged on it.
#[derive(Accounts)]
pub struct PlaceBounty<'info> {
    pub session: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
    #[account(mut, has_one = run, has_one = session)]
    pub player: Account<'info, PlayerState>,
    // On the heap: with a second hero, the accounts would not fit this
    // instruction's stack.
    #[account(has_one = run)]
    pub rival: Box<Account<'info, PlayerState>>,
}

pub fn handle_place_bounty(ctx: Context<PlaceBounty>) -> Result<()> {
    let run = &ctx.accounts.run;
    let monsters = &mut ctx.accounts.monsters;
    let player = &mut ctx.accounts.player;
    let rival = &ctx.accounts.rival;
    require!(run.in_play(Clock::get()?.slot), PawnError::NotRunning);
    // In a duel there is only one head to put it on.
    require!(run.room.seats() > 2, PawnError::NoBounties);
    let hunted = rival.seat != player.seat && !monsters.is_out(rival);
    require!(hunted, PawnError::NoSuchHead);
    require!(player.borrowed == 0, PawnError::BountyInDebt);

    let bounty = run.bounty();
    let head = monsters.bounties[rival.seat as usize] + bounty;
    let most = run.purse * BOUNTY_CAP_PERCENT / 100;
    require!(head <= most, PawnError::BountyFull);
    if monsters.is_dead(player.seat) {
        let avenges = monsters.slain_by[player.seat as usize] == Some(rival.seat);
        require!(avenges && player.revenge == 0, PawnError::NoRevenge);
        let (kept, _) = run.on_falling(player, monsters);
        require!(kept >= bounty, PawnError::TooDear);
        player.revenge = bounty;
    } else {
        player.check_present(monsters)?;
        require!(run.carried(player, monsters) >= bounty, PawnError::TooDear);
        player.pledged += bounty;
    }
    monsters.bounties[rival.seat as usize] = head;
    Ok(())
}
