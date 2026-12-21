//! HELLER is a token with a fixed supply. `open_bank` ties the game to its
//! mint once; `claim_heller` is the faucet for a wallet without a purse.
//!
//! A run starts as a lobby on Solana (`create_run`, `join_run`,
//! `leave_lobby`), where every player puts the room's purse into the run's
//! escrow. `start_run` and `delegate_player` move it to a MagicBlock rollup.
//! There `ready_run` asks MagicBlock's oracle for a draw, and its answer,
//! `begin_run`, wakes the slimes and puts out the chests where the draw says
//! and starts the clock. Then the game is played: players send `move_player`,
//! `attack` and `use_ability`, `tick_run` moves the monsters and wakes the
//! dead ones again, sooner the more the room owes, `open_chest` and
//! `loot_chest` take what a chest holds, `brew_potion` turns the fragments
//! they leave into health, haste or strength, `borrow` takes a loan from the
//! Usurer that makes kills pay more, `sell_loot` turns what the monsters left
//! into HELLER at the Merchant's price of the moment, which heads wherever the
//! oracle's answers to `ask_tide` send it, `buy_ware` and `use_ware` buy and
//! use what he sells, `throw_coins` holds the Usurer off for a moment when he
//! comes for a debt, `place_bounty` puts HELLER on another hero's head, and
//! `leave_run` pays the toll at the gate. Whoever is still inside when time is
//! up loses what a fallen hero loses. When it is over, `settle_run` and
//! `settle_player` send everything back to Solana, where `close_player` pays
//! each player out of the escrow and cleans up, and `mint_ticket` writes out
//! the pawn ticket for what a hero carried out.
//!
//! A player may also take an errand from the Usurer in the lobby
//! (`take_errand`, `send_errand`). It is the one thing that is played on
//! MagicBlock's private rollup, whichever rollup the run is on: `seal_errand`
//! shuts it to everyone but the player, and only then does the oracle's
//! answer, `deal_errand`, write the job into it. `open_errand` sends it back
//! to Solana, where `close_player` gives a player who did it their toll back.
//!
//! Every debtor also has a contract with the Usurer that outlasts the runs.
//! His cut of a run's profit counts toward it at `close_player`, and
//! `repay` pays it down from the wallet.

pub mod constants;
pub mod dice;
mod drawn;
pub mod error;
pub mod gear;
pub mod heller;
pub mod instructions;
pub mod map;
pub mod market;
pub mod monsters;
pub mod oracle;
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
pub mod pawnished {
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
    #[allow(clippy::too_many_arguments)]
    pub fn create_run<'info>(
        ctx: Context<'info, CreateRun<'info>>,
        run_id: u64,
        room: RoomSize,
        dungeon: Dungeon,
        region: Region,
        purse: u64,
        hero: Hero,
        session: Pubkey,
    ) -> Result<()> {
        instructions::create_run::handle_create_run(
            ctx, run_id, room, dungeon, region, purse, hero, session,
        )
    }

    /// Takes the first free seat in a lobby.
    pub fn join_run<'info>(
        ctx: Context<'info, JoinRun<'info>>,
        hero: Hero,
        purse: u64,
        session: Pubkey,
    ) -> Result<()> {
        instructions::join_run::handle_join_run(ctx, hero, purse, session)
    }

    /// Gives the seat up again. The last one out closes the room.
    pub fn leave_lobby<'info>(ctx: Context<'info, LeaveLobby<'info>>) -> Result<()> {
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

    /// Puts the players on their spawns and asks the oracle for the draw the
    /// run begins with. Runs on the rollup, like everything below.
    pub fn ready_run<'info>(ctx: Context<'info, ReadyRun<'info>>) -> Result<()> {
        instructions::ready_run::handle_ready_run(ctx)
    }

    /// The oracle's answer: wakes the slimes, puts out the chests, sets the
    /// first prices and starts the clock.
    pub fn begin_run<'info>(
        ctx: Context<'info, BeginRun<'info>>,
        randomness: [u8; 32],
    ) -> Result<()> {
        instructions::begin_run::handle_begin_run(ctx, randomness)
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

    /// Uses the hero's ability, toward `direction`. `number` counts on
    /// with their steps and swings.
    pub fn use_ability<'info>(
        ctx: Context<'info, UseAbility<'info>>,
        direction: Direction,
        number: u32,
    ) -> Result<()> {
        instructions::use_ability::handle_use_ability(ctx, direction, number)
    }

    /// Sets the hero to work on the chest next to them. `number` counts on
    /// with their steps and swings.
    pub fn open_chest<'info>(ctx: Context<'info, OpenChest<'info>>, number: u32) -> Result<()> {
        instructions::open_chest::handle_open_chest(ctx, number)
    }

    /// Takes what is in that chest, once its lock has given and if no blow
    /// has landed on the hero since.
    pub fn loot_chest<'info>(ctx: Context<'info, OpenChest<'info>>) -> Result<()> {
        instructions::open_chest::handle_loot_chest(ctx)
    }

    /// Borrows from the Usurer at one of his stalls, once per run.
    pub fn borrow(ctx: Context<Borrow>, amount: u64) -> Result<()> {
        instructions::borrow::handle_borrow(ctx, amount)
    }

    /// Sells all of one good in the pouch at the Merchant's stall.
    pub fn sell_loot(ctx: Context<SellLoot>, good: Good, min_heller: u64) -> Result<()> {
        instructions::sell_loot::handle_sell_loot(ctx, good, min_heller)
    }

    /// Buys one of the Merchant's wares at his stall.
    pub fn buy_ware(ctx: Context<BuyWare>, ware: Ware) -> Result<()> {
        instructions::shop::handle_buy_ware(ctx, ware)
    }

    /// Throws a fire flask or drinks a shade draught.
    pub fn use_ware<'info>(
        ctx: Context<'info, UseWare<'info>>,
        ware: Ware,
        direction: Direction,
        number: u32,
    ) -> Result<()> {
        instructions::shop::handle_use_ware(ctx, ware, direction, number)
    }

    /// Looses a bolt or thrusts a pike: the arm a hero found or brought.
    pub fn use_arm<'info>(
        ctx: Context<'info, UseArm<'info>>,
        direction: Direction,
        number: u32,
    ) -> Result<()> {
        instructions::use_arm::handle_use_arm(ctx, direction, number)
    }

    /// Brews a potion from the fragments monsters leave, and drinks it.
    pub fn brew_potion<'info>(
        ctx: Context<'info, BrewPotion<'info>>,
        potion: Potion,
    ) -> Result<()> {
        instructions::brew_potion::handle_brew_potion(ctx, potion)
    }

    /// Puts HELLER on another hero's head, for whoever strikes them down.
    pub fn place_bounty(ctx: Context<PlaceBounty>) -> Result<()> {
        instructions::place_bounty::handle_place_bounty(ctx)
    }

    /// Throws coins in the way of the Usurer, who is after this hero.
    pub fn throw_coins(ctx: Context<ThrowCoins>) -> Result<()> {
        instructions::throw_coins::handle_throw_coins(ctx)
    }

    /// Leaves through the gate once it is open, for the toll and the debt.
    pub fn leave_run(ctx: Context<LeaveRun>, min_home: u64) -> Result<()> {
        instructions::leave_run::handle_leave_run(ctx, min_home)
    }

    /// Asks the oracle where the Merchant's prices head after their next marks.
    pub fn ask_tide(ctx: Context<AskTide>) -> Result<()> {
        instructions::ask_tide::handle_ask_tide(ctx)
    }

    /// The oracle's answer: the next mark of the tide.
    pub fn turn_tide(ctx: Context<TurnTide>, randomness: [u8; 32]) -> Result<()> {
        instructions::turn_tide::handle_turn_tide(ctx, randomness)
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

    /// Writes out the pawn ticket for what a hero carried out of a run that
    /// has been paid out, as a token of its own in their wallet.
    pub fn mint_ticket(ctx: Context<MintTicket>) -> Result<()> {
        instructions::mint_ticket::handle_mint_ticket(ctx)
    }

    /// Back on Solana: pays a player out, less what they owe the Usurer and
    /// his cut toward their contract, and closes their account, and with the
    /// last one the run itself. The rent returns to whoever paid it.
    pub fn close_player<'info>(ctx: Context<'info, ClosePlayer<'info>>) -> Result<()> {
        instructions::close_player::handle_close_player(ctx)
    }

    /// Buys potions and wares from the Merchant in town, into the wallet's
    /// bag: how many of each, in the order of `Potion` and of `Ware`.
    pub fn stock_up(ctx: Context<StockUp>, potions: [u8; 3], wares: [u8; 4]) -> Result<()> {
        instructions::stock_up::handle_stock_up(ctx, potions, wares)
    }

    /// Pays down a debtor's contract with the Usurer out of the wallet.
    pub fn repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
        instructions::repay::handle_repay(ctx, amount)
    }

    /// Offers a pawn ticket on the Pawn Exchange for a price in HELLER.
    pub fn list_ticket(ctx: Context<ListTicket>, price: u64) -> Result<()> {
        instructions::exchange::handle_list_ticket(ctx, price)
    }

    /// Takes a ticket off the Pawn Exchange again.
    pub fn cancel_listing(ctx: Context<CancelListing>) -> Result<()> {
        instructions::exchange::handle_cancel_listing(ctx)
    }

    /// Buys a listed ticket at the price the buyer saw, with what they saw
    /// left in it. The fee is burned.
    pub fn buy_ticket(ctx: Context<BuyTicket>, price: u64, left: u16) -> Result<()> {
        instructions::exchange::handle_buy_ticket(ctx, price, left)
    }

    /// Sells an arm with nothing left in it to the Merchant for its iron.
    pub fn scrap_ticket(ctx: Context<ScrapTicket>) -> Result<()> {
        instructions::scrap_ticket::handle_scrap_ticket(ctx)
    }

    /// Moves a guest's HELLER to the wallet they play with from now on.
    pub fn carry_heller(ctx: Context<CarryHeller>) -> Result<()> {
        instructions::carry_over::handle_carry_heller(ctx)
    }

    /// Moves one of a guest's pawn tickets there too.
    pub fn carry_ticket(ctx: Context<CarryTicket>) -> Result<()> {
        instructions::carry_over::handle_carry_ticket(ctx)
    }

    /// Moves what a guest paid down on one debtor's contract there too.
    pub fn carry_debtor(ctx: Context<CarryDebtor>, hero: Hero) -> Result<()> {
        instructions::carry_over::handle_carry_debtor(ctx, hero)
    }

    /// Moves what a guest bought in town and has not used there too.
    pub fn carry_bag(ctx: Context<CarryBag>) -> Result<()> {
        instructions::carry_over::handle_carry_bag(ctx)
    }

    /// In the lobby: takes an errand from the Usurer, still unwritten.
    pub fn take_errand(ctx: Context<TakeErrand>) -> Result<()> {
        instructions::errand::handle_take_errand(ctx)
    }

    /// Sends the errand to MagicBlock's private rollup.
    pub fn send_errand(ctx: Context<SendErrand>) -> Result<()> {
        instructions::errand::handle_send_errand(ctx)
    }

    /// On the private rollup: shuts the errand to everyone but the player
    /// and asks the oracle which job it is.
    pub fn seal_errand(ctx: Context<SealErrand>) -> Result<()> {
        instructions::errand::handle_seal_errand(ctx)
    }

    /// The oracle's answer: writes the job into the sealed errand.
    pub fn deal_errand(ctx: Context<DealErrand>, randomness: [u8; 32]) -> Result<()> {
        instructions::errand::handle_deal_errand(ctx, randomness)
    }

    /// Opens the errand and sends it back to Solana for all to read.
    pub fn open_errand(ctx: Context<OpenErrand>) -> Result<()> {
        instructions::errand::handle_open_errand(ctx)
    }

    /// Throws away an errand whose player was paid out without it.
    pub fn drop_errand(ctx: Context<DropErrand>) -> Result<()> {
        instructions::errand::handle_drop_errand(ctx)
    }

    /// Takes a name for a wallet, which no other wallet has.
    pub fn set_name(ctx: Context<SetName>, name: String) -> Result<()> {
        instructions::set_name::handle_set_name(ctx, name)
    }
}
