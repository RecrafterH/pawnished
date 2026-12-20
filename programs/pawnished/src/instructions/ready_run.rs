use anchor_lang::{prelude::*, Discriminator};
use ephemeral_rollups_sdk::anchor::vrf;

use crate::{error::PawnError, instruction, monsters::Monsters, oracle, state::*};

/// Anyone may send this. The player accounts follow in seat order and must
/// be writable, which the rollup only allows once they have all arrived: the
/// run can't begin without someone. The oracle's answer gets them too, and
/// puts each hero on the map it draws.
#[vrf]
#[derive(Accounts)]
pub struct ReadyRun<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub run: Account<'info, Run>,
    #[account(mut, has_one = run)]
    pub monsters: Box<Account<'info, Monsters>>,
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

    let mut players = Vec::with_capacity(run.humans());
    for player in PlayerState::load_all(run, ctx.remaining_accounts)? {
        // Nothing is written to them here, but the answer will be.
        require!(
            player.to_account_info().is_writable,
            PawnError::WrongPlayers
        );
        ctx.accounts.monsters.health[player.seat as usize] = player.hero.health();
        players.push(player.key());
    }

    let payer = &ctx.accounts.payer;
    let ask = oracle::request(
        payer.key(),
        instruction::BeginRun::DISCRIMINATOR,
        (run.key(), true),
        ctx.accounts.monsters.key(),
        &players,
    );
    ctx.accounts
        .invoke_signed_vrf(&payer.to_account_info(), &ask)?;
    Ok(())
}
