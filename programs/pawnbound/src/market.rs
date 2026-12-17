//! The Merchant buys gilded dust at a price that moves. It follows a tide
//! that nobody in the room can push, and every sale presses it down for a
//! while, for everyone in the room.

use anchor_lang::prelude::*;

use crate::constants::*;

const WHOLE: u64 = 10_000;

/// How far sales have pressed the price down. Kept with the monsters: only
/// a sale writes it, and it eases off by the clock on its own.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Market {
    /// In hundredths of a percent, as it stood at `tick`.
    pub pressure: u16,
    pub tick: u32,
}

impl Market {
    fn pressure_at(&self, tick: u32) -> u64 {
        let eased = tick.saturating_sub(self.tick) as u64 * PRESSURE_EASE_BPS;
        (self.pressure as u64).saturating_sub(eased)
    }

    /// The price of dust at `tick`, in hundredths of a percent of par.
    pub fn price(&self, seed: u64, tick: u32) -> u64 {
        tide(seed, tick) * (WHOLE - self.pressure_at(tick)) / WHOLE
    }

    /// Books a sale of `dust` in a room with this purse and returns the
    /// price it goes at. A sale presses the price down as it goes, so it is
    /// paid the middle between the price before and after: selling in small
    /// lots gets no better price than selling all at once.
    pub fn sell(&mut self, seed: u64, tick: u32, dust: u64, purse: u64) -> u64 {
        let before = self.pressure_at(tick);
        let after = (before + dust * SALE_PRESSURE_BPS / purse).min(MAX_PRESSURE_BPS);
        self.pressure = after as u16;
        self.tick = tick;
        tide(seed, tick) * (WHOLE - (before + after) / 2) / WHOLE
    }
}

/// The tide: every few seconds the price is headed for a new mark between
/// the floor and the ceiling, and it moves there in a straight line.
fn tide(seed: u64, tick: u32) -> u64 {
    let (wave, into) = ((tick / TIDE_TICKS) as u64, (tick % TIDE_TICKS) as u64);
    let span = TIDE_TICKS as u64;
    (mark(seed, wave) * (span - into) + mark(seed, wave + 1) * into) / span
}

fn mark(seed: u64, wave: u64) -> u64 {
    PRICE_FLOOR_BPS + scramble(seed.wrapping_add(wave)) % (PRICE_CEILING_BPS - PRICE_FLOOR_BPS + 1)
}

/// SplitMix64: one number in, one that looks nothing like it out.
fn scramble(n: u64) -> u64 {
    let mut z = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}
