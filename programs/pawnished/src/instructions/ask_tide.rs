use anchor_lang::{prelude::*, Discriminator};
use ephemeral_rollups_sdk::anchor::vrf;

use crate::{constants::*, error::PawnError, instruction, monsters::Monsters, oracle, state::*};

/// Anyone may send this, once in every wave of the tide.
#[vrf]
#[derive(Accounts)]
pub struct AskTide<'info> {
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

pub fn handle_ask_tide(ctx: Context<AskTide>) -> Result<()> {
    let run = &ctx.accounts.run;
    let slot = Clock::get()?.slot;
    require!(run.in_play(slot), PawnError::NotRunning);
    let monsters = &mut ctx.accounts.monsters;
    // Once per wave: whoever asked again and again could wait for marks they like.
    let wave = run.ticks_at(slot) / TIDE_TICKS;
    require!(wave > monsters.tide_asked, PawnError::AlreadyAsked);
    monsters.tide_asked = wave;

    let payer = &ctx.accounts.payer;
    let ask = oracle::request(
        payer.key(),
        instruction::TurnTide::DISCRIMINATOR,
        (run.key(), false),
        monsters.key(),
        &[],
    );
    ctx.accounts
        .invoke_signed_vrf(&payer.to_account_info(), &ask)?;
    Ok(())
}
