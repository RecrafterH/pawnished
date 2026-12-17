//! An answer of the oracle, turned into as many numbers as it takes.

use anchor_lang::prelude::*;

/// SplitMix64, started from what the oracle sent. The monsters keep one
/// between answers, for what has to be picked while a run is played.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Dice {
    state: u64,
}

impl Dice {
    pub fn new(randomness: &[u8; 32]) -> Self {
        Dice {
            state: u64::from_le_bytes(randomness[..8].try_into().unwrap()),
        }
    }

    /// Dice for one kill: these, mixed with the block the kill landed in,
    /// who made it and the number of their swing. Blocks come a hundred a
    /// second and nobody picks the one their swing lands in, so reading
    /// the dice off the chain does not tell what a kill will leave.
    ///
    /// Only for what has no value outside the run, fragments and hearts.
    /// A block can be nudged by whoever makes it, so nothing that is worth
    /// HELLER may ever be drawn this way: that takes an answer of the
    /// oracle of its own.
    pub fn for_kill(&self, slot: u64, wallet: &Pubkey, number: u32) -> Self {
        let who = u64::from_le_bytes(wallet.to_bytes()[..8].try_into().unwrap());
        let mut dice = Dice {
            state: self.state ^ who ^ slot.rotate_left(32) ^ number as u64,
        };
        // Stirred once, so that neighbouring blocks have nothing in common.
        dice.state = dice.below(u64::MAX);
        dice
    }

    /// A number below `n`.
    pub fn below(&mut self, n: u64) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}
