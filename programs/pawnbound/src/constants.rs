use anchor_lang::prelude::*;

#[constant]
pub const RUN_SEED: &[u8] = b"run";

#[constant]
pub const PLAYER_SEED: &[u8] = b"player";

#[constant]
pub const MONSTERS_SEED: &[u8] = b"monsters";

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

/// A closed lobby has this long to get everyone to the rollup and begin.
/// After that anyone may call the run off, so nobody's seat is stuck there.
#[constant]
pub const START_SECONDS: i64 = 60;

/// MagicBlock's rollups make a block every 10 ms. Everything that happens
/// during a run is timed in rollup slots.
#[constant]
pub const SLOTS_PER_SECOND: u64 = 100;

/// Players walk 5 tiles a second.
#[constant]
pub const STEP_SLOTS: u64 = SLOTS_PER_SECOND / 5;

/// A swing of the weapon takes as long as two steps.
#[constant]
pub const ATTACK_SLOTS: u64 = 2 * STEP_SLOTS;

/// How much too early a step or a swing may arrive, so network jitter doesn't
/// make play stutter. It counts against the next one, so nobody gets faster.
#[constant]
pub const EARLY_SLOTS: u64 = STEP_SLOTS / 2;

/// Monsters act once per tick, four times a second.
#[constant]
pub const TICK_SLOTS: u64 = SLOTS_PER_SECOND / 4;

/// A late call catches up this many ticks at most, so it can never run out
/// of compute. The next call does the rest.
#[constant]
pub const MAX_TICKS_PER_CALL: u32 = 8;

/// Nothing attacks in the first three seconds of a run.
#[constant]
pub const CALM_TICKS: u32 = 12;

/// The most monsters a map can hold.
pub const MAX_MONSTERS: usize = 32;

/// Health is counted in tenths of a heart. Every hero has five hearts.
#[constant]
pub const PLAYER_HEALTH: u16 = 50;

/// How many hits a Gilded Slime takes.
#[constant]
pub const SLIME_HEALTH: u8 = 3;

/// A slime's pounce costs one heart.
#[constant]
pub const SLIME_HIT: u16 = 10;

/// A slime notices players this many steps away.
#[constant]
pub const SLIME_SIGHT: u8 = 4;

/// How far a slime pounces, in tiles.
#[constant]
pub const SLIME_REACH: u8 = 2;

/// The warning before a pounce lands: half a second to step out of its way.
#[constant]
pub const SLIME_WINDUP_TICKS: u8 = 2;

/// A dead slime pays this share of the purse.
#[constant]
pub const SLIME_DROP_PERCENT: u64 = 8;
