use anchor_lang::prelude::*;

#[constant]
pub const RUN_SEED: &[u8] = b"run";

#[constant]
pub const PLAYER_SEED: &[u8] = b"player";

/// The largest room. Every run reserves this many seats.
pub const MAX_SEATS: usize = 8;

/// HELLER has 6 decimals; amounts on chain are always whole base units.
#[constant]
pub const HELLER: u64 = 1_000_000;

/// The purses a host can choose from. Everyone in the room stakes the same.
pub const PURSES: [u64; 3] = [10 * HELLER, 25 * HELLER, 50 * HELLER];

/// After this, anyone may start a lobby, so a host who walks off can't
/// keep the others waiting.
#[constant]
pub const LOBBY_SECONDS: i64 = 30;
