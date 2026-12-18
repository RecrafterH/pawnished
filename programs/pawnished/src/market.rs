//! The Merchant buys gilded dust at a price that moves. It follows a tide
//! that nobody in the room can push or foresee, and every sale presses it
//! down for a while, for everyone in the room.

use anchor_lang::prelude::*;

use crate::{constants::*, dice::Dice, error::PawnError};

const WHOLE: u64 = 10_000;

/// Kept with the monsters. Only a sale and the oracle write it; between
/// them the price moves by the clock on its own.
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
    /// The last wave in which the oracle was asked for a mark.
    pub asked: u32,
}

impl Market {
    /// Draws the first marks of a run.
    pub fn open(&mut self, dice: &mut Dice) {
        self.marks = [mark(dice), mark(dice), mark(dice)];
    }

    /// Notes that the oracle is asked for a mark in this wave. Once per wave:
    /// whoever asked again and again could wait for a mark they like.
    pub fn ask(&mut self, wave: u32) -> Result<()> {
        require!(wave > self.asked, PawnError::AlreadyAsked);
        self.asked = wave;
        Ok(())
    }

    /// Takes a fresh mark in, during `wave`. The two marks the price is
    /// moving between stay as they are, so it never jumps.
    pub fn turn(&mut self, wave: u32, dice: &mut Dice) {
        self.marks = [self.mark_at(wave), self.mark_at(wave + 1), mark(dice)];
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

    /// The price of dust at `tick`, in hundredths of a percent of par.
    pub fn price(&self, tick: u32) -> u64 {
        self.tide(tick) * (WHOLE - self.pressure_at(tick)) / WHOLE
    }

    /// Books a sale of `dust` in a room with this purse and returns the
    /// price it goes at. A sale presses the price down as it goes, so it is
    /// paid the middle between the price before and after: selling in small
    /// lots gets no better price than selling all at once.
    pub fn sell(&mut self, tick: u32, dust: u64, purse: u64) -> u64 {
        let before = self.pressure_at(tick);
        let after = (before + dust * SALE_PRESSURE_BPS / purse).min(MAX_PRESSURE_BPS);
        self.pressure = after as u16;
        self.tick = tick;
        self.tide(tick) * (WHOLE - (before + after) / 2) / WHOLE
    }
}

/// A mark somewhere between the floor and the ceiling.
fn mark(dice: &mut Dice) -> u16 {
    (PRICE_FLOOR_BPS + dice.below(PRICE_CEILING_BPS - PRICE_FLOOR_BPS + 1)) as u16
}
