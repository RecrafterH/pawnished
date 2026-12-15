pub mod constants;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("JDTnMen4dBid2xR6TCtTKxZYChnnQoGdXan3toMG7SUN");

#[program]
pub mod pawnbound {
    use super::*;

    /// Opens a lobby with one purse for the whole room and takes the first seat.
    pub fn create_run(
        ctx: Context<CreateRun>,
        run_id: u64,
        room: RoomSize,
        purse: u64,
        hero: Hero,
    ) -> Result<()> {
        instructions::create_run::handle_create_run(ctx, run_id, room, purse, hero)
    }

    /// Takes the first free seat in a lobby.
    pub fn join_run(ctx: Context<JoinRun>, hero: Hero) -> Result<()> {
        instructions::join_run::handle_join_run(ctx, hero)
    }

    /// Gives the seat up again. The last one out closes the room.
    pub fn leave_lobby(ctx: Context<LeaveLobby>) -> Result<()> {
        instructions::leave_lobby::handle_leave_lobby(ctx)
    }

    /// Closes the lobby and starts the clock. Bots play the empty seats.
    pub fn start_run(ctx: Context<StartRun>) -> Result<()> {
        instructions::start_run::handle_start_run(ctx)
    }
}
