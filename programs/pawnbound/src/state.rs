use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, map::Map};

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

    pub fn run_slots(self) -> u64 {
        match self {
            RoomSize::Solo | RoomSize::Duel => 180 * SLOTS_PER_SECOND,
            RoomSize::Squad | RoomSize::Full => 300 * SLOTS_PER_SECOND,
        }
    }
}

/// Where a run is played. Whoever runs the rollup signs the final state, so
/// only MagicBlock's own validators are allowed, never one named by a client.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Region {
    Asia,
    Europe,
    America,
}

impl Region {
    #[cfg(not(feature = "localnet"))]
    pub fn validator(self) -> Pubkey {
        match self {
            Region::Asia => pubkey!("MAS1Dt9qreoRMQ14YQuhg8UTZMMzDdKhmkZMECCzk57"),
            Region::Europe => pubkey!("MEUGGrYPxKk17hCr7wpT6s8dtNokZj5U2L57vjYMS8e"),
            Region::America => pubkey!("MUS3hc9TCw4cGC12vHNoYcCGzJG1txjgQLZWVoeNHNd"),
        }
    }

    /// The key of the local validator is public, so it must never be allowed
    /// in a build that gets deployed.
    #[cfg(feature = "localnet")]
    pub fn validator(self) -> Pubkey {
        pubkey!("mAGicPQYBMvcYveUZA5F5UNNwyHvfYh5xkLS2Fr1mev")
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
    /// The lobby is closed and the players are moving to the rollup.
    Starting,
    Running,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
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
    pub region: Region,
    pub purse: u64,
    pub phase: Phase,
    /// The wallet in each seat. The default key means empty, and once the
    /// lobby is closed, an empty seat belongs to a bot.
    pub seats: [Pubkey; MAX_SEATS],
    pub opened_at: i64,
    /// The rollup slot at which time is up. Zero until the run begins.
    pub ends_at_slot: u64,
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

    /// Closes the lobby. The host may do it at any time, anyone else once the
    /// room is full or the countdown is over.
    pub fn start(&mut self, caller: Pubkey, now: i64) -> Result<()> {
        require!(self.phase == Phase::Lobby, PawnError::AlreadyStarted);
        let full = self.humans() == self.room.seats();
        let waited = now >= self.opened_at.saturating_add(LOBBY_SECONDS);
        require!(caller == self.host || full || waited, PawnError::NotReady);
        self.phase = Phase::Starting;
        Ok(())
    }

    /// Starts the clock.
    pub fn begin(&mut self, slot: u64) -> Result<()> {
        require!(self.phase == Phase::Starting, PawnError::NotStarting);
        self.phase = Phase::Running;
        self.ends_at_slot = slot + self.room.run_slots();
        Ok(())
    }

    pub fn in_play(&self, slot: u64) -> bool {
        self.phase == Phase::Running && slot < self.ends_at_slot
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
    pub x: u8,
    pub y: u8,
    /// The number of the last step that counted.
    pub last_step: u32,
    /// The rollup slot at which the next step is due.
    pub next_step_slot: u64,
    pub bump: u8,
}

impl PlayerState {
    pub fn new(
        run: Pubkey,
        wallet: Pubkey,
        rent_payer: Pubkey,
        seat: u8,
        hero: Hero,
        bump: u8,
    ) -> Self {
        PlayerState {
            run,
            wallet,
            rent_payer,
            seat,
            hero,
            x: 0,
            y: 0,
            last_step: 0,
            next_step_slot: 0,
            bump,
        }
    }

    /// Walks one tile. Players never block each other.
    pub fn step(&mut self, map: &Map, direction: Direction, number: u32, slot: u64) -> Result<()> {
        require!(number > self.last_step, PawnError::OldStep);
        require!(
            slot + STEP_GRACE_SLOTS >= self.next_step_slot,
            PawnError::TooSoon
        );
        // The map's edge is all wall, so a player is never on tile 0.
        let (x, y) = match direction {
            Direction::Up => (self.x, self.y - 1),
            Direction::Right => (self.x + 1, self.y),
            Direction::Down => (self.x, self.y + 1),
            Direction::Left => (self.x - 1, self.y),
        };
        require!(!map.is_wall(x, y), PawnError::Blocked);
        (self.x, self.y) = (x, y);
        self.last_step = number;
        self.next_step_slot = self.next_step_slot.max(slot) + STEP_SLOTS;
        Ok(())
    }
}
