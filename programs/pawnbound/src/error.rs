use anchor_lang::prelude::*;

#[error_code]
pub enum PawnError {
    #[msg("The purse must be 10, 25 or 50 HELLER")]
    BadPurse,
    #[msg("This run has already started")]
    AlreadyStarted,
    #[msg("Every seat in this room is taken")]
    RoomFull,
    #[msg("Only the host can start before the room is full or the countdown ends")]
    NotReady,
    #[msg("The rent goes back to whoever paid it")]
    WrongRentPayer,
    #[msg("This run is not waiting to begin")]
    NotStarting,
    #[msg("Pass every player of this run, in seat order")]
    WrongPlayers,
    #[msg("This run is not being played right now")]
    NotRunning,
    #[msg("This was sent before something that already counted")]
    OldAction,
    #[msg("Too soon after the last step or swing")]
    TooSoon,
    #[msg("Something is in the way")]
    Blocked,
    #[msg("This hero has fallen")]
    Dead,
    #[msg("The swing hit nothing")]
    Missed,
    #[msg("This run is not over yet")]
    NotOver,
    #[msg("The monsters are behind the clock, send tick_run first")]
    TicksBehind,
}
