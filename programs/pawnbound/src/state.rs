use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum RoomSize {
    Solo,
    Duel,
    Squad,
    Full,
}

impl RoomSize {
    pub fn seats(self) -> usize {
        match self {
            RoomSize::Solo => 1,
            RoomSize::Duel => 2,
            RoomSize::Squad => 4,
            RoomSize::Full => MAX_SEATS,
        }
    }

    pub fn run_seconds(self) -> i64 {
        match self {
            RoomSize::Solo | RoomSize::Duel => 180,
            RoomSize::Squad | RoomSize::Full => 300,
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Hero {
    Garrick,
    Wren,
    Oswin,
    Brannoc,
    Sylvae,
    Kestrel,
    Pell,
    Mags,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Phase {
    Lobby,
    Running,
}

/// One descent into the dungeon: first a lobby, then the run itself.
/// Holds only shared, rarely changing facts.
#[account]
#[derive(InitSpace)]
pub struct Run {
    /// Opened the room. Part of the address, so it never changes.
    pub creator: Pubkey,
    pub run_id: u64,
    /// May start early. Passes on if the host leaves the lobby.
    pub host: Pubkey,
    /// Gets the rent back.
    pub rent_payer: Pubkey,
    pub room: RoomSize,
    pub purse: u64,
    pub phase: Phase,
    /// The wallet in each seat. The default key means empty, and once the run
    /// has started, an empty seat belongs to a bot.
    pub seats: [Pubkey; MAX_SEATS],
    pub opened_at: i64,
    /// Zero until the run starts.
    pub ends_at: i64,
    pub bump: u8,
}

impl Run {
    pub fn humans(&self) -> usize {
        self.seats
            .iter()
            .filter(|s| **s != Pubkey::default())
            .count()
    }

    /// Puts a wallet in the first empty seat and returns the seat number.
    pub fn sit(&mut self, wallet: Pubkey) -> Result<u8> {
        require!(self.phase == Phase::Lobby, PawnError::AlreadyStarted);
        let open = self.room.seats();
        let seat = self.seats[..open]
            .iter()
            .position(|s| *s == Pubkey::default())
            .ok_or(PawnError::RoomFull)?;
        self.seats[seat] = wallet;
        Ok(seat as u8)
    }

    /// Empties a seat. If it was the host's, the next player becomes host.
    pub fn stand(&mut self, seat: u8) -> Result<()> {
        require!(self.phase == Phase::Lobby, PawnError::AlreadyStarted);
        let left = std::mem::take(&mut self.seats[seat as usize]);
        if left == self.host {
            if let Some(next) = self.seats.iter().find(|s| **s != Pubkey::default()) {
                self.host = *next;
            }
        }
        Ok(())
    }

    /// The host may start at any time. Anyone else has to wait until the
    /// room is full or the countdown is over.
    pub fn start(&mut self, caller: Pubkey, now: i64) -> Result<()> {
        require!(self.phase == Phase::Lobby, PawnError::AlreadyStarted);
        let full = self.humans() == self.room.seats();
        let waited = now >= self.opened_at.saturating_add(LOBBY_SECONDS);
        require!(caller == self.host || full || waited, PawnError::NotReady);
        self.phase = Phase::Running;
        self.ends_at = now.saturating_add(self.room.run_seconds());
        Ok(())
    }
}

/// One player in one run.
#[account]
#[derive(InitSpace)]
pub struct PlayerState {
    pub run: Pubkey,
    pub wallet: Pubkey,
    /// Gets the rent back.
    pub rent_payer: Pubkey,
    pub seat: u8,
    pub hero: Hero,
    pub bump: u8,
}
