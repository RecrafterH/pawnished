//! HELLER is a token with a fixed supply. `open_bank` ties the game to its
//! mint once; `claim_heller` is the faucet for a wallet without a purse.
//!
//! A run starts as a lobby on Solana (`create_run`, `join_run`, `leave_lobby`),
//! where every player puts the room's purse into the run's escrow.
//! `start_run` and `delegate_player` move it to a MagicBlock rollup, where
//! `begin_run` starts the clock and the game is played: players send
//! `move_player` and `attack`, `tick_run` moves the monsters, `borrow` takes
//! a loan from the Usurer that makes kills pay more, `sell_dust` turns what
//! the monsters left into HELLER at the Merchant's price of the moment,
//! `throw_coins` holds the Usurer off for a moment when he comes for a debt,
//! and `leave_run` pays the toll at the gate. Whoever is still inside when time is up loses what
//! a fallen hero loses. When it is over, `settle_run` and `settle_player`
//! send everything back to Solana, where `close_player` pays each player out
//! of the escrow and cleans up.

pub mod constants;
pub mod error;
pub mod heller;
pub mod instructions;
pub mod map;
pub mod market;
pub mod monsters;
pub mod state;

use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::anchor::ephemeral;

pub use constants::*;
pub use instructions::*;
pub use market::*;
pub use monsters::*;
pub use state::*;

declare_id!("JDTnMen4dBid2xR6TCtTKxZYChnnQoGdXan3toMG7SUN");

#[ephemeral]
#[program]
pub mod pawnbound {
    use super::*;

    /// Ties the game to its HELLER mint and opens the vault and the faucet.
    pub fn open_bank(ctx: Context<OpenBank>) -> Result<()> {
        instructions::open_bank::handle_open_bank(ctx)
    }

    /// Fills up a wallet that holds too little HELLER for a run.
    pub fn claim_heller(ctx: Context<ClaimHeller>) -> Result<()> {
        instructions::claim_heller::handle_claim_heller(ctx)
    }

    /// Opens a lobby with one purse for the whole room and takes the first
    /// seat. `session` is the key that will play the hero.
    pub fn create_run(
        ctx: Context<CreateRun>,
        run_id: u64,
        room: RoomSize,
        region: Region,
        purse: u64,
        hero: Hero,
        session: Pubkey,
    ) -> Result<()> {
        instructions::create_run::handle_create_run(ctx, run_id, room, region, purse, hero, session)
    }

    /// Takes the first free seat in a lobby.
    pub fn join_run(ctx: Context<JoinRun>, hero: Hero, purse: u64, session: Pubkey) -> Result<()> {
        instructions::join_run::handle_join_run(ctx, hero, purse, session)
    }

    /// Gives the seat up again. The last one out closes the room.
    pub fn leave_lobby(ctx: Context<LeaveLobby>) -> Result<()> {
        instructions::leave_lobby::handle_leave_lobby(ctx)
    }

    /// Closes the lobby, funds the monsters' drops from the vault and moves
    /// the run and its monsters to their rollup. Bots get the empty seats.
    pub fn start_run(ctx: Context<StartRun>) -> Result<()> {
        instructions::start_run::handle_start_run(ctx)
    }

    /// Moves one player of a closed lobby to the run's rollup.
    pub fn delegate_player(ctx: Context<DelegatePlayer>) -> Result<()> {
        instructions::delegate_player::handle_delegate_player(ctx)
    }

    /// Puts players and monsters on their spawns and starts the clock. Runs
    /// on the rollup, like everything below.
    pub fn begin_run<'info>(ctx: Context<'info, BeginRun<'info>>) -> Result<()> {
        instructions::begin_run::handle_begin_run(ctx)
    }

    /// Walks one tile. `number` goes up with every step or swing the client
    /// sends, so one that arrives late can't be played out of order.
    pub fn move_player(ctx: Context<MovePlayer>, direction: Direction, number: u32) -> Result<()> {
        instructions::move_player::handle_move_player(ctx, direction, number)
    }

    /// Hits the monster on the next tile. A kill pays a share of the
    /// player's stake: the purse and what they borrowed.
    pub fn attack<'info>(
        ctx: Context<'info, Attack<'info>>,
        direction: Direction,
        number: u32,
    ) -> Result<()> {
        instructions::attack::handle_attack(ctx, direction, number)
    }

    /// Borrows from the Usurer at one of his stalls, once per run.
    pub fn borrow(ctx: Context<Borrow>, amount: u64) -> Result<()> {
        instructions::borrow::handle_borrow(ctx, amount)
    }

    /// Sells all the dust in the pouch at the Merchant's stall.
    pub fn sell_dust(ctx: Context<SellDust>, min_heller: u64) -> Result<()> {
        instructions::sell_dust::handle_sell_dust(ctx, min_heller)
    }

    /// Throws coins in the way of the Usurer, who is after this hero.
    pub fn throw_coins(ctx: Context<ThrowCoins>) -> Result<()> {
        instructions::throw_coins::handle_throw_coins(ctx)
    }

    /// Leaves through the gate once it is open, for the toll and the debt.
    pub fn leave_run(ctx: Context<LeaveRun>, min_home: u64) -> Result<()> {
        instructions::leave_run::handle_leave_run(ctx, min_home)
    }

    /// Lets the monsters act for the time that has passed.
    pub fn tick_run<'info>(ctx: Context<'info, TickRun<'info>>) -> Result<()> {
        instructions::tick_run::handle_tick_run(ctx)
    }

    /// Ends the run and sends it back to Solana with its monsters.
    pub fn settle_run<'info>(ctx: Context<'info, SettleRun<'info>>) -> Result<()> {
        instructions::settle_run::handle_settle_run(ctx)
    }

    /// Sends one player of an ended run back to Solana.
    pub fn settle_player(ctx: Context<SettlePlayer>) -> Result<()> {
        instructions::settle_player::handle_settle_player(ctx)
    }

    /// Back on Solana: pays a player out, less what they owe the Usurer, and
    /// closes their account, and with the last one the run itself. The rent
    /// returns to whoever paid it.
    pub fn close_player(ctx: Context<ClosePlayer>) -> Result<()> {
        instructions::close_player::handle_close_player(ctx)
    }
}
