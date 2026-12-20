//! The Merchant buys what monsters leave at prices that move, one for each
//! good. A price follows a tide that nobody in the room can push or
//! foresee, and every sale of a good presses its price down for a while,
//! for everyone in the room.

use anchor_lang::prelude::*;

use crate::{constants::*, dice::Dice};

const WHOLE: u64 = 10_000;

/// How many goods there are.
pub const GOODS: usize = 3;

/// What a monster leaves for the Merchant. Dust is gold dust the Mint melts
/// into coin, plate is the iron blanks for its press, and feathers are the
/// quills the Usurer's contracts are written with.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Good {
    Dust,
    Plate,
    Feather,
}

impl Good {
    pub const ALL: [Good; GOODS] = [Good::Dust, Good::Plate, Good::Feather];

    /// The floor and the ceiling of its price. All three bands have the
    /// same middle, so no good is worth more than another over a run: they
    /// differ in how far they swing.
    pub const fn band(self) -> (u64, u64) {
        match self {
            Good::Dust => (DUST_FLOOR_BPS, DUST_CEILING_BPS),
            Good::Plate => (PRICE_FLOOR_BPS, PRICE_CEILING_BPS),
            Good::Feather => (FEATHER_FLOOR_BPS, FEATHER_CEILING_BPS),
        }
    }

    /// How far a whole purse's worth of it, sold at once, presses its price down.
    pub const fn pressure(self) -> u64 {
        match self {
            Good::Feather => FEATHER_PRESSURE_BPS,
            _ => SALE_PRESSURE_BPS,
        }
    }
}

/// The market of one good, kept with the monsters. Only a sale and the
/// oracle write it; between them the price moves by the clock on its own.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Market {
    /// How far sales have pressed the price down, in hundredths of a
    /// percent, as it stood at `tick`.
    pub pressure: u16,
    pub tick: u32,
    /// The tide, in hundredths of a percent of par: where the price stood
    /// when `wave` began, where it is headed, and where it heads after that.
    /// The oracle draws every mark on its own, shortly before the price
    /// turns toward it, so nobody knows the tide further ahead than that.
    pub marks: [u16; 3],
    pub wave: u32,
}

impl Market {
    /// Draws the first marks of a run.
    pub fn open(&mut self, good: Good, dice: &mut Dice) {
        self.marks = [mark(good, dice), mark(good, dice), mark(good, dice)];
    }

    /// Takes a fresh mark in, during `wave`. The two marks the price is
    /// moving between stay as they are, so it never jumps.
    pub fn turn(&mut self, good: Good, wave: u32, dice: &mut Dice) {
        self.marks = [self.mark_at(wave), self.mark_at(wave + 1), mark(good, dice)];
        self.wave = wave;
    }

    /// Past the last mark the oracle has sent, the tide stands still.
    fn mark_at(&self, wave: u32) -> u16 {
        self.marks[wave.saturating_sub(self.wave).min(2) as usize]
    }

    /// The tide moves from one mark to the next in a straight line.
    fn tide(&self, tick: u32) -> u64 {
        let (wave, into) = (tick / TIDE_TICKS, (tick % TIDE_TICKS) as u64);
        let (from, to) = (self.mark_at(wave) as u64, self.mark_at(wave + 1) as u64);
        let span = TIDE_TICKS as u64;
        (from * (span - into) + to * into) / span
    }

    fn pressure_at(&self, tick: u32) -> u64 {
        let eased = tick.saturating_sub(self.tick) as u64 * PRESSURE_EASE_BPS;
        (self.pressure as u64).saturating_sub(eased)
    }

    /// The price at `tick`, in hundredths of a percent of par.
    pub fn price(&self, tick: u32) -> u64 {
        self.tide(tick) * (WHOLE - self.pressure_at(tick)) / WHOLE
    }

    /// Books a sale of this much of `good` in a room with this purse and
    /// returns the price it goes at. A sale presses the price down as it
    /// goes, so it is paid the middle between the price before and after:
    /// selling in small lots gets no better price than selling all at once.
    pub fn sell(&mut self, good: Good, tick: u32, amount: u64, purse: u64) -> u64 {
        let before = self.pressure_at(tick);
        let after = (before + amount * good.pressure() / purse).min(MAX_PRESSURE_BPS);
        self.pressure = after as u16;
        self.tick = tick;
        self.tide(tick) * (WHOLE - (before + after) / 2) / WHOLE
    }
}

/// A mark somewhere between a good's floor and its ceiling.
fn mark(good: Good, dice: &mut Dice) -> u16 {
    let (floor, ceiling) = good.band();
    (floor + dice.below(ceiling - floor + 1)) as u16
}
