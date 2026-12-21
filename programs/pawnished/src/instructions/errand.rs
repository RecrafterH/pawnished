use anchor_lang::{
    prelude::*,
    system_program::{transfer, Transfer},
    Discriminator,
};
use ephemeral_rollups_sdk::{
    access_control::{
        instructions::{CloseEphemeralPermissionCpi, CreateEphemeralPermissionCpi},
        structs::{
            EphemeralMembersArgs, EphemeralPermission, Member, ACCOUNT_SIGNATURES_FLAG,
            PERMISSION_SEED, TX_BALANCES_FLAG, TX_LOGS_FLAG, TX_MESSAGE_FLAG,
        },
    },
    anchor::{commit, delegate, vrf, vrf_callback},
    consts::{MAGIC_ACCOUNT_VAULT_ID, MAGIC_PROGRAM_ID, PERMISSION_PROGRAM_ID},
    cpi::DelegateConfig,
    ephem::{FoldableIntentBuilder, MagicIntentBundleBuilder},
    ephemeral_accounts::rent,
};

use crate::{constants::*, error::PawnError, instruction, oracle, state::*};

/// What its reader may see of an errand: the account, and every
/// transaction that touched it. Nobody else is a member, so nobody else
/// sees either. The reader has no say over the permission itself.
const READS: u8 = TX_LOGS_FLAG | TX_BALANCES_FLAG | TX_MESSAGE_FLAG | ACCOUNT_SIGNATURES_FLAG;

/// A player in a lobby takes an errand from the Usurer: an empty sheet so
/// far. Whoever pays the player's rent pays this one's too, and gets both
/// back together.
#[derive(Accounts)]
pub struct TakeErrand<'info> {
    #[account(mut, address = player.rent_payer @ PawnError::WrongRentPayer)]
    pub payer: Signer<'info>,
    /// Still on Solana and still a lobby: an errand is taken before the
    /// run, never once it is known how the run went.
    #[account(constraint = run.phase == Phase::Lobby @ PawnError::NotInLobby)]
    pub run: Account<'info, Run>,
    #[account(has_one = run)]
    pub player: Account<'info, PlayerState>,
    #[account(
        init,
        payer = payer,
        space = 8 + Errand::INIT_SPACE,
        seeds = [ERRAND_SEED, run.key().as_ref(), player.wallet.as_ref()],
        bump
    )]
    pub errand: Account<'info, Errand>,
    /// What this wallet was asked last time. Made with its first errand.
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Asked::INIT_SPACE,
        seeds = [ASKED_SEED, player.wallet.as_ref()],
        bump
    )]
    pub asked: Account<'info, Asked>,
    pub system_program: Program<'info, System>,
}

pub fn handle_take_errand(ctx: Context<TakeErrand>) -> Result<()> {
    let player = &ctx.accounts.player;
    ctx.accounts.asked.bump = ctx.bumps.asked;
    ctx.accounts.errand.set_inner(Errand {
        run: player.run,
        wallet: player.wallet,
        reader: player.session,
        rent_payer: player.rent_payer,
        job: None,
        alone: ctx.accounts.run.room == RoomSize::Solo,
        last: ctx.accounts.asked.job,
        sealed_at: None,
        bump: ctx.bumps.errand,
    });
    // On the private rollup the errand itself pays for the permission that
    // hides it, and is given that much to take along.
    transfer(
        CpiContext::new(
            ctx.accounts.system_program.key(),
            Transfer {
                from: ctx.accounts.payer.to_account_info(),
                to: ctx.accounts.errand.to_account_info(),
            },
        ),
        rent(EphemeralPermission::size_of(1) as u32),
    )
}

/// Sends an errand to MagicBlock's private rollup, whichever rollup the
/// run itself is played on. Anyone may pay for this.
#[delegate]
#[derive(Accounts)]
pub struct SendErrand<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    /// CHECK: ours, and loaded as an `Errand` in the handler. It can't be
    /// typed here: Anchor would write to it after the handover.
    #[account(mut, del, owner = crate::ID)]
    pub errand: UncheckedAccount<'info>,
}

pub fn handle_send_errand(ctx: Context<SendErrand>) -> Result<()> {
    let errand = Errand::try_deserialize(&mut &ctx.accounts.errand.try_borrow_data()?[..])?;
    ctx.accounts.delegate_errand(
        &ctx.accounts.payer,
        &[ERRAND_SEED, errand.run.as_ref(), errand.wallet.as_ref()],
        DelegateConfig {
            validator: Some(Region::Private.validator()),
            ..Default::default()
        },
    )?;
    Ok(())
}

/// On the private rollup: shuts the errand to everyone but its reader, and
/// only then asks the oracle which job it is. The answer is written into
/// an account that is already hidden, by a transaction only its reader may
/// look up. Anyone may send this, once.
#[vrf]
#[derive(Accounts)]
pub struct SealErrand<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        mut,
        seeds = [ERRAND_SEED, errand.run.as_ref(), errand.wallet.as_ref()],
        bump = errand.bump
    )]
    pub errand: Account<'info, Errand>,
    /// CHECK: the errand's permission, at its address under the permission program
    #[account(
        mut,
        seeds = [PERMISSION_SEED, errand.key().as_ref()],
        bump,
        seeds::program = PERMISSION_PROGRAM_ID
    )]
    pub permission: UncheckedAccount<'info>,
    /// CHECK: MagicBlock's permission program
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: UncheckedAccount<'info>,
    /// CHECK: the rollup's vault, which keeps the permission's rent
    #[account(mut, address = MAGIC_ACCOUNT_VAULT_ID)]
    pub ephemeral_vault: UncheckedAccount<'info>,
    /// CHECK: the rollup's own program
    #[account(address = MAGIC_PROGRAM_ID)]
    pub magic_program: UncheckedAccount<'info>,
    /// CHECK: the oracle's queue on a rollup
    #[account(mut, address = oracle::QUEUE)]
    pub oracle_queue: UncheckedAccount<'info>,
    /// CHECK: signs the request, see `oracle::IDENTITY`
    #[account(address = oracle::IDENTITY)]
    pub program_identity: UncheckedAccount<'info>,
}

pub fn handle_seal_errand(ctx: Context<SealErrand>) -> Result<()> {
    let errand = &mut ctx.accounts.errand;
    require!(errand.sealed_at.is_none(), PawnError::ErrandSealed);
    errand.sealed_at = Some(Clock::get()?.unix_timestamp);

    let sheet = errand.to_account_info();
    CreateEphemeralPermissionCpi {
        payer: sheet.clone(),
        permissioned_account: sheet,
        permission: ctx.accounts.permission.to_account_info(),
        vault: ctx.accounts.ephemeral_vault.to_account_info(),
        magic_program: ctx.accounts.magic_program.to_account_info(),
        permission_program: ctx.accounts.permission_program.to_account_info(),
        args: EphemeralMembersArgs {
            is_private: true,
            members: vec![Member {
                flags: READS,
                pubkey: errand.reader,
            }],
        },
    }
    .invoke_signed(&[&[
        ERRAND_SEED,
        errand.run.as_ref(),
        errand.wallet.as_ref(),
        &[errand.bump],
    ]])?;

    let payer = &ctx.accounts.payer;
    let ask = oracle::request_for(
        payer.key(),
        instruction::DealErrand::DISCRIMINATOR,
        errand.key(),
    );
    ctx.accounts
        .invoke_signed_vrf(&payer.to_account_info(), &ask)?;
    Ok(())
}

/// Only the oracle can send this: it is the answer to `seal_errand`.
#[vrf_callback]
#[derive(Accounts)]
pub struct DealErrand<'info> {
    #[account(mut)]
    pub errand: Account<'info, Errand>,
}

pub fn handle_deal_errand(ctx: Context<DealErrand>, randomness: [u8; 32]) -> Result<()> {
    let errand = &mut ctx.accounts.errand;
    // The oracle answers anyone who asks it to, so an answer only counts
    // once the errand is shut: no job is ever written where it can be read.
    require!(errand.sealed_at.is_some(), PawnError::ErrandUnsealed);
    // One job, whatever is answered a second time.
    if errand.job.is_none() {
        let jobs = Job::dealt(errand.alone, errand.last);
        let [a, b, c, d, ..] = randomness;
        let drawn = u32::from_le_bytes([a, b, c, d]) as usize;
        errand.job = Some(jobs[drawn % jobs.len()]);
    }
    Ok(())
}

/// Opens an errand: its permission is closed and it goes back to Solana,
/// where everyone can read it. Its reader may do that whenever they like,
/// which they do once they are out of the run. Anyone may once the run it
/// was taken for is long over, so that none stays sealed for good.
#[commit]
#[derive(Accounts)]
pub struct OpenErrand<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        mut,
        seeds = [ERRAND_SEED, errand.run.as_ref(), errand.wallet.as_ref()],
        bump = errand.bump
    )]
    pub errand: Account<'info, Errand>,
    /// CHECK: the errand's permission, at its address under the permission program
    #[account(
        mut,
        seeds = [PERMISSION_SEED, errand.key().as_ref()],
        bump,
        seeds::program = PERMISSION_PROGRAM_ID
    )]
    pub permission: UncheckedAccount<'info>,
    /// CHECK: MagicBlock's permission program
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: UncheckedAccount<'info>,
    /// CHECK: the rollup's vault, which gives the permission's rent back
    #[account(mut, address = MAGIC_ACCOUNT_VAULT_ID)]
    pub ephemeral_vault: UncheckedAccount<'info>,
}

pub fn handle_open_errand(ctx: Context<OpenErrand>) -> Result<()> {
    let errand = &ctx.accounts.errand;
    let now = Clock::get()?.unix_timestamp;
    let late = errand
        .sealed_at
        .is_some_and(|sealed| now >= sealed + ERRAND_SEALED_SECONDS);
    require!(
        ctx.accounts.payer.key() == errand.reader || late,
        PawnError::ErrandNotYours
    );

    let permission = &ctx.accounts.permission;
    if permission.owner == &PERMISSION_PROGRAM_ID && !permission.data_is_empty() {
        let sheet = errand.to_account_info();
        CloseEphemeralPermissionCpi {
            payer: sheet.clone(),
            permissioned_account: sheet.clone(),
            permission: permission.to_account_info(),
            authority: sheet,
            vault: ctx.accounts.ephemeral_vault.to_account_info(),
            magic_program: ctx.accounts.magic_program.to_account_info(),
            permission_program: ctx.accounts.permission_program.to_account_info(),
            authority_is_signer: false,
        }
        .invoke_signed(&[&[
            ERRAND_SEED,
            errand.run.as_ref(),
            errand.wallet.as_ref(),
            &[errand.bump],
        ]])?;
    }
    MagicIntentBundleBuilder::new(
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.magic_context.to_account_info(),
        ctx.accounts.magic_program.to_account_info(),
    )
    .commit_and_undelegate(&[errand.to_account_info()])
    .build_and_invoke()?;
    Ok(())
}

/// Back on Solana: throws away an errand whose player was paid out without
/// it, and gives its rent back. Anyone may send this.
#[derive(Accounts)]
pub struct DropErrand<'info> {
    #[account(mut, close = rent)]
    pub errand: Account<'info, Errand>,
    /// CHECK: the player the errand was for, at their address. Gone, see the handler.
    #[account(seeds = [PLAYER_SEED, errand.run.as_ref(), errand.wallet.as_ref()], bump)]
    pub player: UncheckedAccount<'info>,
    /// CHECK: only receives the rent it paid for the errand.
    #[account(mut, address = errand.rent_payer @ PawnError::WrongRentPayer)]
    pub rent: UncheckedAccount<'info>,
}

pub fn handle_drop_errand(ctx: Context<DropErrand>) -> Result<()> {
    require!(ctx.accounts.player.data_is_empty(), PawnError::NotOver);
    Ok(())
}
