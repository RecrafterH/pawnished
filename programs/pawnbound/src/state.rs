use anchor_lang::prelude::*;

use crate::{constants::*, error::PawnError, map::Map, monsters::Monsters};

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
    /// Over, or called off before it began. The accounts go back to Solana.
    Ended,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

impl Direction {
    /// The next tile in this direction. Only ask from a floor tile: the map's
    /// edge is all wall, so floor always has a neighbour.
    pub fn from(self, x: u8, y: u8) -> (u8, u8) {
        match self {
            Direction::Up => (x, y - 1),
            Direction::Right => (x + 1, y),
            Direction::Down => (x, y + 1),
            Direction::Left => (x - 1, y),
        }
    }
}

/// The game's HELLER. It signs for the vault that pays what monsters drop
/// and for the faucet that hands out starting purses.
#[account]
#[derive(InitSpace)]
pub struct Bank {
    pub mint: Pubkey,
    pub bump: u8,
    pub vault_bump: u8,
    pub faucet_bump: u8,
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
    /// When the lobby closed.
    pub started_at: i64,
    /// The rollup slot at which time is up. Zero until the run begins.
    pub ends_at_slot: u64,
    pub bump: u8,
    pub escrow_bump: u8,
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

    /// Empties a seat in the lobby. If it was the host's, the next player
    /// becomes host.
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

    /// Empties a seat once the run is over.
    pub fn dismiss(&mut self, seat: u8) -> Result<()> {
        require!(self.phase == Phase::Ended, PawnError::NotOver);
        self.seats[seat as usize] = Pubkey::default();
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
        self.started_at = now;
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

    /// What one dead slime pays.
    pub fn slime_drop(&self) -> u64 {
        self.purse * SLIME_DROP_PERCENT / 100
    }

    /// The most this run's monsters can pay. The vault puts it into the
    /// run's escrow when the lobby closes, so a run never promises HELLER
    /// that another one has already paid out.
    pub fn drop_budget(&self) -> u64 {
        Map::of(self.room).slimes().len() as u64 * self.slime_drop()
    }

    /// What a player gets from the escrow once the run is over, and how much
    /// of what they lost is burned. `won` is what their kills paid.
    pub fn payout(&self, won: u64, dead: bool) -> (u64, u64) {
        // Called off before it began: everyone gets their purse back.
        if self.ends_at_slot == 0 {
            return (self.purse, 0);
        }
        if !dead {
            return (self.purse + won, 0);
        }
        let kept = self.purse * KEPT_ON_DEATH_PERCENT / 100;
        let lost = self.purse - kept + won;
        (kept, lost * DEATH_BURN_PERCENT / 100)
    }

    /// How many monster ticks a running run has seen by `slot`. The count
    /// stops when time is up.
    pub fn ticks_at(&self, slot: u64) -> u32 {
        let began = self.ends_at_slot - self.room.run_slots();
        ((slot.min(self.ends_at_slot) - began) / TICK_SLOTS) as u32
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
    /// The number of the last step or swing that counted.
    pub last_action: u32,
    /// The rollup slot at which the next one is due.
    pub next_action_slot: u64,
    /// HELLER won in this run so far.
    pub heller: u64,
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
            last_action: 0,
            next_action_slot: 0,
            heller: 0,
            bump,
        }
    }

    /// Loads a run's players from the accounts that follow an instruction's
    /// own. All of them must be there, in seat order, so nobody is left out.
    pub fn load_all<'info>(
        run: &Account<'info, Run>,
        accounts: &'info [AccountInfo<'info>],
    ) -> Result<Vec<Account<'info, PlayerState>>> {
        require!(accounts.len() == run.humans(), PawnError::WrongPlayers);
        let wallets = run.seats.iter().filter(|w| **w != Pubkey::default());
        wallets
            .zip(accounts)
            .map(|(wallet, account)| {
                let player = Account::<PlayerState>::try_from(account)?;
                require!(
                    player.run == run.key() && player.wallet == *wallet,
                    PawnError::WrongPlayers
                );
                Ok(player)
            })
            .collect()
    }

    /// Checks that this player may act now and books the time it takes.
    pub fn spend(&mut self, monsters: &Monsters, number: u32, slot: u64, cost: u64) -> Result<()> {
        require!(!monsters.is_dead(self.seat), PawnError::Dead);
        require!(number > self.last_action, PawnError::OldAction);
        require!(
            slot + EARLY_SLOTS >= self.next_action_slot,
            PawnError::TooSoon
        );
        self.last_action = number;
        self.next_action_slot = self.next_action_slot.max(slot) + cost;
        Ok(())
    }

    /// Walks one tile. Walls and monsters are in the way, other players are not.
    pub fn step(
        &mut self,
        map: &Map,
        monsters: &Monsters,
        direction: Direction,
        number: u32,
        slot: u64,
    ) -> Result<()> {
        self.spend(monsters, number, slot, STEP_SLOTS)?;
        let (x, y) = direction.from(self.x, self.y);
        require!(
            !map.is_wall(x, y) && monsters.at(x, y).is_none(),
            PawnError::Blocked
        );
        (self.x, self.y) = (x, y);
        Ok(())
    }
}
