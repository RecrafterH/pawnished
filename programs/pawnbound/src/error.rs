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
    #[msg("This step was sent before one that already counted")]
    OldStep,
    #[msg("Too soon after the last step")]
    TooSoon,
    #[msg("There is a wall in the way")]
    Blocked,
}
