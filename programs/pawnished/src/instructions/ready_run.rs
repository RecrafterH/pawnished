use anchor_lang::{prelude::*, Discriminator};
use ephemeral_rollups_sdk::anchor::vrf;

use crate::{error::PawnError, instruction, map::Map, monsters::Monsters, oracle, state::*};

/// Anyone may send this. The player accounts follow in seat order and are
/// written to, which the rollup only allows once they have all arrived: the
/// run can't begin without someone.
#[vrf]
#[derive(Accounts)]
pub struct ReadyRun<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Account<'info, Monsters>,
    /// CHECK: the oracle's queue on a rollup
    #[account(mut, address = oracle::QUEUE)]
    pub oracle_queue: UncheckedAccount<'info>,
    /// CHECK: signs the request, see `oracle::IDENTITY`
    #[account(address = oracle::IDENTITY)]
    pub program_identity: UncheckedAccount<'info>,
}

pub fn handle_ready_run<'info>(ctx: Context<'info, ReadyRun<'info>>) -> Result<()> {
    let run = &ctx.accounts.run;
    require!(run.phase == Phase::Starting, PawnError::NotStarting);

    let map = Map::of(run.room);
    for mut player in PlayerState::load_all(run, ctx.remaining_accounts)? {
        (player.x, player.y) = map.spawn(player.seat as usize);
        ctx.accounts.monsters.health[player.seat as usize] = player.hero.health();
        player.exit(&crate::ID)?;
    }

    let payer = &ctx.accounts.payer;
    let ask = oracle::request(
        payer.key(),
        instruction::BeginRun::DISCRIMINATOR,
        (run.key(), true),
        ctx.accounts.monsters.key(),
    );
    ctx.accounts
        .invoke_signed_vrf(&payer.to_account_info(), &ask)?;
    Ok(())
}
