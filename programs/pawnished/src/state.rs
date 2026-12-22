use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::PawnError,
    map::Map,
    market::{Good, GOODS},
    monsters::Monsters,
};

/// The dungeons under the town. Each has its own maps, its own pack and
/// its own master.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Dungeon {
    OldMint,
    Blackwood,
    Hoard,
}

impl Dungeon {
    /// What its master leaves whoever strikes the last blow.
    pub fn trophy(self) -> Gear {
        match self {
            Dungeon::OldMint => Gear::Hammer,
            Dungeon::Blackwood => Gear::Fang,
            Dungeon::Hoard => Gear::Scale,
        }
    }

    /// The arm its master leaves in some runs, in place of the trophy. The
    /// Mintmaster's trophy is his arm.
    pub fn arm(self) -> Option<Gear> {
        match self {
            Dungeon::OldMint => None,
            Dungeon::Blackwood => Some(Gear::Lash),
            Dungeon::Hoard => Some(Gear::Blade),
        }
    }
}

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
            RoomSize::Solo | RoomSize::Duel => RUN_SECONDS * SLOTS_PER_SECOND,
            RoomSize::Squad | RoomSize::Full => LONG_RUN_SECONDS * SLOTS_PER_SECOND,
        }
    }

    /// How many monsters the Usurer's errand asks a hero to kill here, and
    /// how many of those that fly.
    pub fn errand_kills(self) -> u16 {
        match self {
            RoomSize::Solo | RoomSize::Duel => ERRAND_KILLS,
            RoomSize::Squad | RoomSize::Full => LONG_ERRAND_KILLS,
        }
    }

    pub fn errand_fliers(self) -> u8 {
        match self {
            RoomSize::Solo | RoomSize::Duel => ERRAND_FLIERS,
            RoomSize::Squad | RoomSize::Full => LONG_ERRAND_FLIERS,
        }
    }

    /// How long the hounds are out after time is up, before the run ends.
    pub fn overtime_slots(self) -> u64 {
        let seconds = match self {
            RoomSize::Solo | RoomSize::Duel => OVERTIME_SECONDS,
            RoomSize::Squad | RoomSize::Full => LONG_OVERTIME_SECONDS,
        };
        seconds * SLOTS_PER_SECOND
    }

    /// The warning before a slime's pounce lands, in ticks.
    pub fn windup_ticks(self) -> u8 {
        match self {
            RoomSize::Solo => SOLO_WINDUP_TICKS,
            _ => SLIME_WINDUP_TICKS,
        }
    }

    /// The share of what a debtor carries that an imp's blow takes.
    pub fn collection_fee_percent(self) -> u64 {
        match self {
            RoomSize::Solo => SOLO_COLLECTION_FEE_PERCENT,
            _ => COLLECTION_FEE_PERCENT,
        }
    }

    /// The hits the dungeon's master takes.
    pub fn master_health(self) -> u8 {
        MASTER_HEALTH[self as usize]
    }

    /// How many kills pay in full before a run's monsters have left all
    /// their dust.
    pub fn paid_kills(self) -> u64 {
        PAID_KILLS[self as usize]
    }

    /// How much of a run passes between two calls on the loans.
    pub fn call_in_slots(self) -> u64 {
        self.run_slots() * CALL_IN_PERCENT / 100
    }

    /// How far into a run the gate opens. Larger rooms open sooner, so more
    /// of their players get out.
    pub fn gate_slots(self) -> u64 {
        match self {
            RoomSize::Solo | RoomSize::Duel => self.run_slots() * GATE_PERCENT / 100,
            RoomSize::Squad | RoomSize::Full => self.run_slots() * LONG_GATE_PERCENT / 100,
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
    /// MagicBlock's private rollup. A room is only opened here by someone
    /// who asks for it: it stands in one place, far from most players.
    Private,
}

impl Region {
    #[cfg(not(feature = "localnet"))]
    pub fn validator(self) -> Pubkey {
        match self {
            Region::Asia => pubkey!("MAS1Dt9qreoRMQ14YQuhg8UTZMMzDdKhmkZMECCzk57"),
            Region::Europe => pubkey!("MEUGGrYPxKk17hCr7wpT6s8dtNokZj5U2L57vjYMS8e"),
            Region::America => pubkey!("MUS3hc9TCw4cGC12vHNoYcCGzJG1txjgQLZWVoeNHNd"),
            Region::Private => pubkey!("MTEWGuqxUpYZGFJQcp8tLN7x5v9BSeoFHYWQQ3n3xzo"),
        }
    }

    /// The key of the local validator is public, so it must never be allowed
    /// in a build that gets deployed.
    #[cfg(feature = "localnet")]
    pub fn validator(self) -> Pubkey {
        pubkey!("mAGicPQYBMvcYveUZA5F5UNNwyHvfYh5xkLS2Fr1mev")
    }
}

/// What a hero can find in a run and carry out of it. Each has a pawn
/// ticket of its own. A ring or a purse is worn in later runs, and so is
/// one of the pets; the hammer and the fang are trophies.
#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace,
)]
pub enum Gear {
    #[default]
    None,
    Hammer,
    Ring,
    Purse,
    Hound,
    Ferret,
    Fang,
    Scale,
    Crossbow,
    Pike,
    Lash,
    Blade,
}

impl Gear {
    /// How many kinds the Pawn Exchange keeps a last price for: more than
    /// there are, so a new kind needs no room made for it.
    pub const ROOM: usize = 24;

    /// What a chest can hold.
    pub const FOUND: [Gear; 7] = [
        Gear::Ring,
        Gear::Purse,
        Gear::Hound,
        Gear::Ferret,
        Gear::Crossbow,
        Gear::Pike,
        Gear::Lash,
    ];

    /// The name on its pawn ticket.
    pub const fn name(self) -> &'static str {
        match self {
            Gear::None => "",
            Gear::Hammer => "The Mintmaster's Hammer",
            Gear::Ring => "Ring of Greed",
            Gear::Purse => "Muffled Purse",
            Gear::Hound => "Hound",
            Gear::Ferret => "Ferret",
            Gear::Fang => "The Alpha's Fang",
            Gear::Scale => "The Dragon's Scale",
            Gear::Crossbow => "Crossbow",
            Gear::Pike => "Pike",
            Gear::Lash => "The Usurer's Lash",
            Gear::Blade => "Brimstone Blade",
        }
    }

    /// The dungeon it can only come from, by the name on its ticket. What
    /// a chest may hold in any of them comes from none in particular.
    pub const fn found_in(self) -> Option<&'static str> {
        match self {
            Gear::Hammer => Some("The Old Mint"),
            Gear::Fang => Some("Blackwood"),
            Gear::Scale | Gear::Blade => Some("The Dragon's Hoard"),
            _ => None,
        }
    }

    /// Where a hero wears it: 0 for what goes on the hand or the belt, 1
    /// for a pet at their heels, 2 for an arm beside their own weapon.
    /// Nothing else is worn.
    pub const fn slot(self) -> Option<usize> {
        match self {
            Gear::Ring | Gear::Purse => Some(0),
            Gear::Hound | Gear::Ferret => Some(1),
            Gear::Hammer | Gear::Crossbow | Gear::Pike | Gear::Lash | Gear::Blade => Some(2),
            Gear::None | Gear::Fang | Gear::Scale => None,
        }
    }

    /// What an arm holds when it is found, and what a hero takes of that
    /// into one run. Nothing for what is no arm.
    pub const fn charges(self) -> (u16, u8) {
        match self {
            Gear::Crossbow => (CROSSBOW_CHARGES, CROSSBOW_A_RUN),
            Gear::Pike => (PIKE_CHARGES, PIKE_A_RUN),
            Gear::Lash => (LASH_CHARGES, LASH_A_RUN),
            Gear::Blade => (BLADE_CHARGES, BLADE_A_RUN),
            Gear::Hammer => (HAMMER_CHARGES, HAMMER_A_RUN),
            _ => (0, 0),
        }
    }
}

/// What is left in an arm. It is kept with the ticket, like its stub. A
/// run takes its share at the door, and only a hero who leaves the lobby
/// again puts it back: an arm with nothing left is a keepsake.
#[account]
#[derive(InitSpace)]
pub struct Charges {
    pub left: u16,
}

/// What the Merchant sells down in the dungeon. It is used up in the run
/// it was bought in and never leaves it.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Ware {
    /// Thrown: fire over the first monster in its way and all around it.
    Flask,
    /// Drunk: for a few seconds no monster notices the hero.
    Shade,
    /// Carried: the one blow that would fell the hero leaves them a heart.
    /// It does nothing against the Usurer.
    Writ,
    /// Carried: the Tollkeeper takes less at the gate.
    Token,
}

/// What a wallet has bought from the Merchant in town and not used up:
/// potions in the order of `Potion`, wares in the order of `Ware`. A hero
/// going down takes out of it what they may carry, and what they bring
/// back up unused goes in again.
#[account]
#[derive(InitSpace)]
pub struct Bag {
    pub wallet: Pubkey,
    pub potions: [u8; 3],
    pub wares: [u8; 4],
    pub bump: u8,
}

impl Bag {
    /// Hands a hero what they may carry into such a room, as much of it as
    /// the bag holds.
    pub fn pack(&mut self, player: &mut PlayerState, room: RoomSize) {
        for potion in Potion::ALL {
            let i = potion as usize;
            let most = player.hero.max_potions(potion, room);
            player.bottles[i] = self.potions[i].min(most);
            self.potions[i] -= player.bottles[i];
        }
        for i in 0..self.wares.len() {
            player.packed[i] = self.wares[i].min(WARE_CARRY[i]);
            player.wares[i] = player.packed[i];
            self.wares[i] -= player.packed[i];
        }
    }

    /// Takes back what a hero brought up again.
    pub fn take_back(&mut self, (potions, wares): ([u8; 3], [u8; 4])) {
        for (held, back) in self.potions.iter_mut().zip(potions) {
            *held = held.saturating_add(back);
        }
        for (held, back) in self.wares.iter_mut().zip(wares) {
            *held = held.saturating_add(back);
        }
    }
}

/// The stub the Usurer keeps of every pawn ticket he writes out. It says
/// what the ticket is for, so no other token passes for one, and which hero
/// wears it, so nobody wears it in a second run meanwhile. It stays with
/// the ticket whoever holds that.
#[account]
#[derive(InitSpace)]
pub struct Stub {
    pub mint: Pubkey,
    pub gear: Gear,
    /// The player account of the hero who wore it last, and the slot they
    /// put it on at. It is theirs until that account is closed.
    pub wearer: Pubkey,
    pub worn_at_slot: u64,
}

impl Stub {
    /// Whether nobody wears the ticket in a run right now. `last` is the
    /// player account the stub names: it is gone once their run is paid out.
    pub fn is_free(&self, last: &AccountInfo, slot: u64) -> bool {
        self.wearer == Pubkey::default()
            || last.data_is_empty()
            || slot > self.worn_at_slot + STUB_HOLD_SLOTS
    }
}

/// What a wallet calls itself.
#[account]
#[derive(InitSpace)]
pub struct Profile {
    pub wallet: Pubkey,
    #[max_len(NAME_MAX)]
    pub name: String,
    pub named_at_slot: u64,
    pub bump: u8,
}

/// The claim on a name, at an address made from the name in small letters.
/// While it stands, nobody else takes that name.
#[account]
#[derive(InitSpace)]
pub struct NameClaim {
    pub wallet: Pubkey,
    /// Whoever paid the rent, which goes back to them.
    pub payer: Pubkey,
    pub bump: u8,
}

/// A pawn ticket offered on the Pawn Exchange. It may hand the ticket to
/// whoever pays the price, and nothing else.
#[account]
#[derive(InitSpace)]
pub struct Listing {
    /// Whoever paid the rent, which goes back to them.
    pub payer: Pubkey,
    pub seller: Pubkey,
    pub mint: Pubkey,
    pub gear: Gear,
    /// In HELLER, fee included: what the buyer pays.
    pub price: u64,
    pub bump: u8,
}

/// One ticket sold on the Pawn Exchange.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Sale {
    pub gear: Gear,
    pub price: u64,
    pub buyer: Pubkey,
    /// Solana's clock, in seconds.
    pub at: i64,
}

/// What the Pawn Exchange remembers: its last sales, the newest written
/// over the oldest, and what each kind of ticket went for last.
#[account]
#[derive(InitSpace)]
pub struct Exchange {
    pub sold: u64,
    pub sales: [Sale; SALES_KEPT],
    pub last_price: [u64; Gear::ROOM],
}

impl Exchange {
    pub fn record(&mut self, sale: Sale) {
        self.sales[self.sold as usize % SALES_KEPT] = sale;
        self.last_price[sale.gear as usize] = sale.price;
        self.sold += 1;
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

/// What a hero's own weapon reaches from where they stand.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The tile in front.
    Front,
    /// The tiles in front, in a line.
    Line,
    /// The tile in front and the one on either side of it.
    Sweep,
    /// The first thing a few tiles away in a line.
    Thrown,
}

impl Hero {
    /// What they owe the Usurer on their contract.
    pub const fn debt(self) -> u64 {
        HERO_DEBTS[self as usize]
    }

    /// Garrick's armour is worth a heart, and Wren is a heart short for
    /// being so light on her feet.
    pub const fn health(self) -> u16 {
        match self {
            Hero::Garrick => PLAYER_HEALTH + HEART,
            Hero::Wren => PLAYER_HEALTH - HEART,
            _ => PLAYER_HEALTH,
        }
    }

    /// Every hero fights with a weapon of their own: Garrick's sword,
    /// Wren's dagger, Oswin's vials, Brannoc's axe, Sylvae's glaive,
    /// Kestrel's twin blades, Pell's crook and Mags's mallet.
    pub fn reach(self) -> Reach {
        match self {
            Hero::Garrick | Hero::Wren | Hero::Kestrel | Hero::Mags => Reach::Front,
            Hero::Sylvae | Hero::Pell => Reach::Line,
            Hero::Brannoc => Reach::Sweep,
            Hero::Oswin => Reach::Thrown,
        }
    }

    /// The slots a swing takes: the more a weapon reaches or the harder it
    /// lands, the slower it is.
    pub fn swing_slots(self) -> u64 {
        let percent = match self {
            Hero::Wren => 80,
            Hero::Garrick | Hero::Kestrel | Hero::Pell => 100,
            Hero::Sylvae | Hero::Mags => 130,
            Hero::Brannoc => 160,
            Hero::Oswin => 180,
        };
        ATTACK_SLOTS * percent / 100
    }

    /// What a blow costs another hero. Pell's crook is quick and far
    /// reaching, and lands half as hard for it.
    pub fn player_hit(self) -> u16 {
        match self {
            Hero::Pell => PLAYER_HIT / 2,
            _ => PLAYER_HIT,
        }
    }

    /// The slots after which a hero's ability is ready again.
    pub fn ability_slots(self) -> u64 {
        let seconds = match self {
            Hero::Garrick | Hero::Oswin | Hero::Brannoc => ABILITY_SECONDS,
            Hero::Sylvae => SNARE_SECONDS,
            Hero::Wren | Hero::Kestrel | Hero::Pell | Hero::Mags => ESCAPE_SECONDS,
        };
        seconds * SLOTS_PER_SECOND
    }

    /// The fragments a potion takes this hero.
    pub fn brew_fragments(self) -> u8 {
        match self {
            Hero::Oswin => ALCHEMIST_BREW_FRAGMENTS,
            _ => BREW_FRAGMENTS,
        }
    }

    /// The potions of one kind this hero may drink in a run in such a room.
    pub fn max_potions(self, potion: Potion, room: RoomSize) -> u8 {
        let long = matches!(room, RoomSize::Squad | RoomSize::Full);
        let most = match potion {
            Potion::Healing if long => LONG_RUN_HEALS,
            _ => MAX_POTIONS,
        };
        match self {
            Hero::Oswin => most + ALCHEMIST_MORE_POTIONS,
            _ => most,
        }
    }
}

/// What fragments brew into, each from a colour of its own.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Potion {
    Healing,
    Haste,
    Strength,
}

impl Potion {
    pub const ALL: [Potion; 3] = [Potion::Healing, Potion::Haste, Potion::Strength];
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

#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace,
)]
pub enum Direction {
    Up,
    Right,
    #[default]
    Down,
    Left,
}

impl Direction {
    pub const ALL: [Direction; 4] = [
        Direction::Up,
        Direction::Right,
        Direction::Down,
        Direction::Left,
    ];

    pub fn opposite(self) -> Direction {
        match self {
            Direction::Up => Direction::Down,
            Direction::Right => Direction::Left,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
        }
    }

    /// The two directions across this one.
    pub fn sides(self) -> [Direction; 2] {
        match self {
            Direction::Up | Direction::Down => [Direction::Left, Direction::Right],
            Direction::Left | Direction::Right => [Direction::Up, Direction::Down],
        }
    }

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

/// What one of a wallet's debtors has paid off the debt they came to the
/// Usurer with. It lives on Solana and outlasts every run: his cut of each
/// run's profit counts toward it, and so does whatever the wallet brings to
/// his stall. Once it is paid, the debtor is redeemed and he takes no more.
#[account]
#[derive(InitSpace)]
pub struct Contract {
    pub wallet: Pubkey,
    pub hero: Hero,
    pub repaid: u64,
    /// The run whose pawn ticket is still to be written out for them, or
    /// the default key for none, and what the ticket is for. It waits here
    /// so that no payout ever waits for a ticket. Should a second one fall
    /// due meanwhile, it takes the place of the first.
    pub ticket_run: Pubkey,
    pub ticket_gear: Gear,
    pub bump: u8,
}

impl Contract {
    pub fn ticket_due(&self) -> bool {
        self.ticket_run != Pubkey::default()
    }

    pub fn owed(&self) -> u64 {
        self.hero.debt().saturating_sub(self.repaid)
    }

    /// The Usurer's cut of what a run paid above the purse it cost. A run
    /// without profit pays him nothing, so he never eats into a stake.
    pub fn cut(&self, profit: u64) -> u64 {
        (profit * CUT_PERCENT / 100).min(self.owed())
    }
}

/// What a wallet has done down there, over all its runs and debtors. It is
/// written when a run pays out and by nothing else, so it cannot be dressed
/// up. Nothing is paid on it: it is a record, and what the rankings read.
#[account]
#[derive(InitSpace)]
pub struct Record {
    pub wallet: Pubkey,
    pub runs: u32,
    /// Runs they walked out of through the gate.
    pub escapes: u32,
    /// Runs in which the Usurer collected from them.
    pub collected: u32,
    /// HELLER that came home above the purses, and purses that did not.
    pub won: u64,
    pub lost: u64,
    /// The largest loan they carried out through the gate.
    pub biggest_loan: u64,
    pub bump: u8,
}

impl Record {
    /// Notes one run that has just paid `home` to the wallet. A room called
    /// off before it began was no run.
    pub fn note(&mut self, run: &Run, player: &PlayerState, monsters: &Monsters, home: u64) {
        if run.ends_at_slot == 0 {
            return;
        }
        self.runs += 1;
        self.won += home.saturating_sub(run.purse);
        self.lost += run.purse.saturating_sub(home);
        if monsters.collected[player.seat as usize] > 0 {
            self.collected += 1;
        }
        if player.left_at_slot != 0 {
            self.escapes += 1;
            self.biggest_loan = self.biggest_loan.max(player.borrowed);
        }
    }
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
    pub dungeon: Dungeon,
    /// Which of the dungeon's maps for this size of room the run is played
    /// on. The oracle's draw picks it as the run begins.
    pub layout: u8,
    pub region: Region,
    pub purse: u64,
    pub phase: Phase,
    /// The wallet in each seat. The default key means empty, and once the
    /// lobby is closed, an empty seat belongs to a bot.
    pub seats: [Pubkey; MAX_SEATS],
    pub opened_at: i64,
    /// When the lobby closed.
    pub started_at: i64,
    /// The rollup slot at which the run ends, when the hounds have had
    /// their time. Zero until the run begins.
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
        self.ends_at_slot = slot + self.room.run_slots() + self.room.overtime_slots();
        Ok(())
    }

    pub fn in_play(&self, slot: u64) -> bool {
        self.phase == Phase::Running && slot < self.ends_at_slot
    }

    /// The most the Usurer lends a player of this run.
    pub fn loan_limit(&self) -> u64 {
        LOAN_PURSES * self.purse
    }

    /// The dust the first dead slime of a run leaves a killer who has
    /// borrowed this much, counted by what it fetches at par.
    pub fn slime_drop(&self, borrowed: u64) -> u64 {
        (self.purse + borrowed) * SLIME_DROP_PERCENT / 100
    }

    /// The dust one point of the Mintmaster's health knocks off him, for
    /// whoever struck the blow and has borrowed this much.
    pub fn master_drop(&self, borrowed: u64) -> u64 {
        self.slime_drop(borrowed) * MASTER_DUST_PERCENT / 100
    }

    /// The most this run can pay: all the dust of its monsters, its chests
    /// and the Mintmaster, sold at the ceiling. The vault puts it into the
    /// run's escrow when the lobby closes, so a run never promises HELLER
    /// that another one has already paid out. A loan itself needs no
    /// HELLER: what a player takes home never exceeds their purse and what
    /// their dust fetched.
    pub fn drop_budget(&self) -> u64 {
        let chests = Map::of(self).chests() as u64 * self.slime_drop(self.loan_limit());
        let hoard = self.room.master_health() as u64 * self.master_drop(self.loan_limit());
        (self.loot_budget() + chests + hoard) * PRICE_CEILING_BPS / 10_000
    }

    /// All that a run's slimes and their like ever leave, of every good
    /// and counted at par. They keep coming back, so each kill takes a
    /// share of what is left of this and the dungeon slowly runs dry. A
    /// chest is opened once and the Mintmaster falls once, so theirs needs
    /// no such pool.
    pub fn loot_budget(&self) -> u64 {
        self.room.paid_kills() * self.slime_drop(self.loan_limit())
    }

    /// The good this run is after, known from the lobby on. It goes round
    /// with the number of the run.
    pub fn wanted(&self) -> Good {
        Good::ALL[(self.run_id % GOODS as u64) as usize]
    }

    /// The tick at which the gate opens.
    pub fn gate_tick(&self) -> u32 {
        (self.room.gate_slots() / TICK_SLOTS) as u32
    }

    /// What the Tollkeeper pays for what a hero still carries at the gate,
    /// each good at his share of the Merchant's price for it.
    pub fn gate_sale(&self, loot: &[u64; GOODS], monsters: &Monsters, slot: u64) -> u64 {
        let tick = self.ticks_at(slot);
        let worth = |good: Good| loot[good as usize] * monsters.price(good, tick) / 10_000;
        Good::ALL
            .into_iter()
            .map(|good| worth(good) * GATE_SALE_PERCENT / 100)
            .sum()
    }

    /// The HELLER a player carries: the purse, what they have won and what
    /// is left of a loan after its fee, less what the Usurer and his
    /// imps collected, what they threw at him and what a Pinchbat has of
    /// theirs, and what they put on other heads. Loot is not HELLER until
    /// it is sold.
    pub fn carried(&self, player: &PlayerState, monsters: &Monsters) -> u64 {
        self.purse + player.heller + player.borrowed
            - player.spent
            - player.pledged
            - player.loan_fee()
            - player.thrown
            - monsters.collected[player.seat as usize]
            - monsters.fees[player.seat as usize]
            - monsters.stolen[player.seat as usize]
    }

    /// What one throw of coins in the Usurer's way costs a player now.
    pub fn throw_cost(&self, player: &PlayerState, monsters: &Monsters) -> u64 {
        let carried = self.carried(player, monsters);
        (carried * THROW_PERCENT / 100).max(HELLER).min(carried)
    }

    /// What a player gets from the escrow once the run is over, and how much
    /// is burned. The Usurer is paid first, out of what the hero carried.
    pub fn payout(&self, player: &PlayerState, monsters: &Monsters) -> (u64, u64) {
        // Called off before it began: everyone gets their purse back.
        if self.ends_at_slot == 0 {
            return (self.purse, 0);
        }
        let fee_burned = player.loan_fee() * LOAN_FEE_BURN_PERCENT / 100
            + monsters.fees[player.seat as usize] * COLLECTION_FEE_BURN_PERCENT / 100;
        let carried = self.carried(player, monsters);

        // Out through the gate: debt and toll as they stood at that moment.
        if player.left_at_slot != 0 {
            let toll = self.toll_of(player, monsters, player.left_at_slot);
            let owed = self.debt(player, monsters, player.left_at_slot) + toll;
            let burned = fee_burned + toll * TOLL_BURN_PERCENT / 100;
            return (carried.saturating_sub(owed), burned);
        }
        let (kept, lost) = self.on_falling(player, monsters);
        let burn = match monsters.slain_by[player.seat as usize] {
            Some(_) => KILL_BURN_PERCENT,
            None => DEATH_BURN_PERCENT,
        };
        // A bounty on whoever struck them down comes out of what they kept.
        let home = kept.saturating_sub(player.revenge);
        (home, fee_burned + lost * burn / 100)
    }

    /// What the Usurer gives back of the toll to a hero who did `job` and
    /// was paid `home`: no more than a share of the purse, and never the
    /// part of the toll that is burned. It is the hero's own toll, which
    /// is still in the escrow, so nothing is paid that was not paid in.
    pub fn errand_refund(
        &self,
        player: &PlayerState,
        monsters: &Monsters,
        job: Job,
        home: u64,
    ) -> u64 {
        // Whoever fell paid no toll, and neither did whoever came home
        // with nothing: there was nothing made to take it from.
        if player.left_at_slot == 0 || home == 0 || !job.done(self, player, home) {
            return 0;
        }
        let toll = self.toll_of(player, monsters, player.left_at_slot);
        let kept = toll - toll * TOLL_BURN_PERCENT / 100;
        kept.min(self.purse * ERRAND_REFUND_PERCENT / 100)
    }

    /// One bounty in this room.
    pub fn bounty(&self) -> u64 {
        self.purse * BOUNTY_PERCENT / 100
    }

    /// What a hero keeps and what they lose when they fall, or are still
    /// inside when the run ends, which the Usurer treats the same. He is paid
    /// first, and a debt stops growing when the hero falls.
    pub fn on_falling(&self, player: &PlayerState, monsters: &Monsters) -> (u64, u64) {
        let lost_at = match monsters.fell_at[player.seat as usize] {
            0 => self.ends_at_slot,
            ticks => self.slot_of_tick(ticks),
        };
        let left = self
            .carried(player, monsters)
            .saturating_sub(self.debt(player, monsters, lost_at));
        let kept = left.min(self.purse * KEPT_ON_DEATH_PERCENT / 100);
        (kept, left - kept)
    }

    /// What striking down a hero pays: a share of what they lose by it. The
    /// Usurer has been paid by then, so a debtor's loan is never among it,
    /// and neither is what a debtor won with it: a friend could otherwise
    /// strike them down and carry it out past the gate for them. From a
    /// debtor the killer gets no more than from a hero with a bare purse.
    pub fn spoils(&self, fallen: &PlayerState, monsters: &Monsters) -> u64 {
        let (_, lost) = self.on_falling(fallen, monsters);
        let bare = self.purse - self.purse * KEPT_ON_DEATH_PERCENT / 100;
        let taken = if fallen.borrowed > 0 {
            lost.min(bare)
        } else {
            lost
        };
        taken * KILLER_PERCENT / 100
    }

    /// The rollup slot at which the gate opens. The Usurer lends until
    /// then, and until then a debt gathers interest.
    pub fn gate_opens_at_slot(&self) -> u64 {
        self.began_at_slot() + self.room.gate_slots()
    }

    /// What a player owes at `slot`. Interest runs until the gate opens.
    /// Then the loans are called in, and a debt doubles at every call until
    /// time is up: after that the hounds do his collecting. What the lash
    /// and the blade have cost comes on top and does not double. One the
    /// Usurer has collected is paid.
    pub fn debt(&self, player: &PlayerState, monsters: &Monsters, slot: u64) -> u64 {
        if monsters.collected[player.seat as usize] > 0 {
            return 0;
        }
        let gate = self.gate_opens_at_slot();
        let called = slot.min(self.time_up_slot()).saturating_sub(gate);
        let calls = called / self.room.call_in_slots();
        (player.debt_at(slot.min(gate)) << calls) + player.charged
    }

    /// Whether a hero can still pay for a blow of an arm that costs `price`.
    /// Before the Usurer has collected it goes on the debt, which always
    /// takes it. After, he takes it at once, from what they carry.
    pub fn can_pay(&self, player: &PlayerState, monsters: &Monsters, price: u64) -> bool {
        monsters.collected[player.seat as usize] == 0 || self.carried(player, monsters) >= price
    }

    /// Puts the price of an arm on a player's account. Before the Usurer
    /// has collected it is owed like the loan. After, there is no debt left
    /// for it to join, so he takes it at once out of what the hero carries.
    pub fn charge(&self, player: &mut PlayerState, monsters: &mut Monsters, price: u64) {
        let seat = player.seat as usize;
        if monsters.collected[seat] > 0 {
            let taken = price.min(self.carried(player, monsters));
            monsters.collected[seat] += taken;
        } else {
            player.charged += price;
        }
    }

    /// Whether a player's debt has reached the red line at `slot`.
    pub fn is_over_the_line(&self, player: &PlayerState, monsters: &Monsters, slot: u64) -> bool {
        let debt = self.debt(player, monsters, slot);
        debt > 0 && debt * 100 >= self.carried(player, monsters) * LIQUIDATION_PERCENT
    }

    /// The toll for this hero: less for one who carries the Tollkeeper's
    /// Token, and never more than `TOLL_CAP_PERCENT` of what they made below.
    /// The Tollkeeper takes his toll out of the winnings: the purse a hero
    /// came down with, and what the Usurer is owed, are not his to touch.
    pub fn toll_of(&self, player: &PlayerState, monsters: &Monsters, slot: u64) -> u64 {
        let off = match player.wares[Ware::Token as usize] {
            0 => 0,
            _ => TOKEN_PERCENT,
        };
        let toll = self.toll(slot) * (100 - off) / 100;
        let kept_back = self.purse + self.debt(player, monsters, slot);
        let made = self.carried(player, monsters).saturating_sub(kept_back);
        toll.min(made * TOLL_CAP_PERCENT / 100)
    }

    /// What a ware costs in this room.
    pub fn price(&self, ware: Ware) -> u64 {
        self.purse * WARE_PERCENT[ware as usize] / 100
    }

    /// The toll for leaving at `slot`: it falls in a straight line from the
    /// moment the gate opens until time is up, and climbs to the late fee
    /// while the hounds are out.
    pub fn toll(&self, slot: u64) -> u64 {
        let share = match self.room {
            RoomSize::Solo => SOLO_TOLL_PERCENT,
            _ => 100,
        };
        let of_purse = |percent: u64| self.purse * percent * share / 10_000;
        let (start, end, late) = (
            of_purse(TOLL_START_PERCENT),
            of_purse(TOLL_END_PERCENT),
            of_purse(LATE_TOLL_PERCENT),
        );
        let (gate, up) = (self.gate_opens_at_slot(), self.time_up_slot());
        if slot <= up {
            let open_for = slot.max(gate) - gate;
            return start - (start - end) * open_for / (up - gate);
        }
        let over_for = slot.min(self.ends_at_slot) - up;
        end + (late - end) * over_for / (self.ends_at_slot - up)
    }

    /// The rollup slot at which the run began.
    pub fn began_at_slot(&self) -> u64 {
        self.time_up_slot() - self.room.run_slots()
    }

    /// The rollup slot at which time is up and the hounds are loosed. The
    /// run itself ends when they have had their time.
    pub fn time_up_slot(&self) -> u64 {
        self.ends_at_slot - self.room.overtime_slots()
    }

    /// The tick at which time is up.
    pub fn time_up_tick(&self) -> u32 {
        (self.room.run_slots() / TICK_SLOTS) as u32
    }

    /// The rollup slot by which this many ticks were due.
    pub fn slot_of_tick(&self, ticks: u32) -> u64 {
        self.began_at_slot() + ticks as u64 * TICK_SLOTS
    }

    /// How many monster ticks a running run has seen by `slot`. The count
    /// stops when the run ends.
    pub fn ticks_at(&self, slot: u64) -> u32 {
        ((slot.min(self.ends_at_slot) - self.began_at_slot()) / TICK_SLOTS) as u32
    }
}

/// What the Usurer may ask of a debtor in one run. Every job is done by
/// walking out through the gate, and can be read off what the run leaves
/// behind on Solana.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Job {
    /// Kill as many monsters as the room asks.
    Slayer,
    /// Strike down the dungeon's master.
    Kingslayer,
    /// Kill the dungeon's fliers: Pinchbats, Wisps or Wyrmlings.
    Fowler,
    /// Open as many chests as the map asks.
    Locksmith,
    /// Home with half again what the purse was.
    HalfAgain,
    /// Borrow all the Usurer lends, and out through the gate all the same.
    DeepInDebt,
    /// Sell the Merchant plate for a share of the purse.
    Smith,
    /// Out through the gate with an arm that was found down there.
    Armed,
    /// Strike down another debtor, or the bot in their seat. Never dealt
    /// to who plays alone, so it stands last.
    Rival,
}

impl Job {
    pub const ALL: [Job; 9] = [
        Job::Slayer,
        Job::Kingslayer,
        Job::Fowler,
        Job::Locksmith,
        Job::HalfAgain,
        Job::DeepInDebt,
        Job::Smith,
        Job::Armed,
        Job::Rival,
    ];

    /// The jobs a player can be dealt: all of them, but for the one that
    /// needs a rival where there is none, and the one they had last.
    pub fn dealt(alone: bool, last: Option<Job>) -> Vec<Job> {
        let mut jobs = Job::ALL[..Job::ALL.len() - alone as usize].to_vec();
        jobs.retain(|job| Some(*job) != last);
        jobs
    }

    /// Whether a hero who went out through the gate and came `home` with
    /// that much has done it.
    pub fn done(self, run: &Run, player: &PlayerState, home: u64) -> bool {
        let deeds = &player.deeds;
        match self {
            Job::Slayer => deeds.kills >= run.room.errand_kills(),
            Job::Kingslayer => deeds.master,
            Job::Fowler => deeds.fliers >= run.room.errand_fliers(),
            Job::Locksmith => deeds.chests as usize >= Map::of(run).errand_chests(),
            Job::HalfAgain => home * 100 >= run.purse * ERRAND_PROFIT_PERCENT,
            Job::DeepInDebt => player.borrowed >= run.loan_limit(),
            Job::Smith => deeds.plate * 100 >= run.purse * ERRAND_PLATE_PERCENT,
            Job::Armed => player.find.charges().0 > 0,
            Job::Rival => deeds.rivals > 0,
        }
    }
}

/// What a hero has done in a run that an errand can ask for, counted as
/// it happens.
#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace,
)]
pub struct Deeds {
    /// The monsters they killed that left loot. The Usurer's imps and
    /// hounds leave none and are not counted, nor are the bots.
    pub kills: u16,
    /// Those of them that fly.
    pub fliers: u8,
    pub chests: u8,
    /// The debtors and bots they struck down.
    pub rivals: u8,
    /// Whether theirs was the last blow at the dungeon's master.
    pub master: bool,
    /// The HELLER the Merchant paid them for plate.
    pub plate: u64,
}

/// The Usurer's errand for one player in one run. It is taken in the lobby
/// as an empty sheet and sent to MagicBlock's private rollup. There it is
/// shut to everyone but `reader`, and only then is the job drawn and
/// written in: the player can read it, their rivals cannot. Opened, it
/// comes back to Solana for all to see, and `close_player` pays for a job
/// done.
#[account]
#[derive(InitSpace)]
pub struct Errand {
    pub run: Pubkey,
    pub wallet: Pubkey,
    /// The key that plays the hero: the only one that may read the errand
    /// while it is sealed.
    pub reader: Pubkey,
    /// Gets the rent back.
    pub rent_payer: Pubkey,
    /// None until the oracle has drawn it.
    pub job: Option<Job>,
    /// Whether its run is played alone, with nobody to strike down.
    pub alone: bool,
    /// What the Usurer asked of this wallet last time, not to be asked again.
    pub last: Option<Job>,
    /// When it was sealed, by the private rollup's clock.
    pub sealed_at: Option<i64>,
    pub bump: u8,
}

/// What the Usurer last asked of a wallet, kept from one run to the next
/// so that no errand is dealt twice in a row, and what came of it.
#[account]
#[derive(InitSpace)]
pub struct Asked {
    pub job: Option<Job>,
    pub bump: u8,
    /// The run the last errand that was paid out belonged to.
    pub run: Pubkey,
    /// What it paid back of the toll. Nothing if it was left undone.
    pub back: u64,
}

impl Asked {
    pub fn address(wallet: &Pubkey, bump: u8) -> Result<Pubkey> {
        Pubkey::create_program_address(&[ASKED_SEED, wallet.as_ref(), &[bump]], &crate::ID)
            .map_err(|_| error!(PawnError::WrongPlayers))
    }
}

/// One player in one run.
#[account]
#[derive(InitSpace)]
pub struct PlayerState {
    pub run: Pubkey,
    /// Owns the hero: the purse comes out of this wallet and whatever the
    /// run pays goes back into it.
    pub wallet: Pubkey,
    /// Plays the hero: the only key that signs for them until the run is
    /// closed. It is the wallet itself, or a key the wallet named when it
    /// sat down, so that it is asked once and not at every step. All this key
    /// can ever put at risk is the purse of this one run.
    pub session: Pubkey,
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
    /// HELLER won in this run so far, from selling loot and from other heroes.
    pub heller: u64,
    /// What is in the pouch of each good, counted by what it fetches at
    /// par. Whoever falls with it loses it.
    pub loot: [u64; GOODS],
    /// HELLER thrown in the Usurer's way. It stays in the run's escrow and
    /// goes back to the vault with the rest.
    pub thrown: u64,
    /// What the Usurer lent, fee included. Zero means no loan.
    pub borrowed: u64,
    /// The rollup slot of the loan. Its interest runs from here.
    pub borrowed_at_slot: u64,
    /// Fragments picked up from monsters, by the potion their colour
    /// brews. They are worth nothing outside the run.
    pub fragments: [u8; 3],
    /// Potions drunk in this run, of each kind.
    pub potions: [u8; 3],
    /// Potions brought from town and not yet drunk, of each kind. One of
    /// them is drunk where there are not the fragments to brew it.
    pub bottles: [u8; 3],
    /// The rollup slot until which a potion of haste works.
    pub hasted_until_slot: u64,
    /// The rollup slot until which a potion of strength works.
    pub strong_until_slot: u64,
    /// The rollup slot from which a kill may give a heart again.
    pub next_heart_slot: u64,
    /// The rollup slot from which the hero's ability is ready again.
    pub ability_slot: u64,
    /// The rollup slot at which the lock of the chest the hero is working
    /// on gives. Zero while they are at none.
    pub chest_slot: u64,
    /// The wounds they had when they set to it. One more, and the chest
    /// stays shut.
    pub chest_wounds: u16,
    /// The rollup slot at which the hero went out through the gate. Zero
    /// while they are inside.
    pub left_at_slot: u64,
    /// What the Tollkeeper paid them for what they still carried there.
    pub gate_sale: u64,
    /// What they have found in this run: the Mintmaster's hammer if they
    /// struck him down, or what a chest held. Out through the gate with
    /// it, and its pawn ticket is theirs. One find a run: the hammer takes
    /// the place of what a chest held, and nothing takes the hammer's.
    pub find: Gear,
    /// What they wear, by `Gear::slot`.
    pub worn: [Gear; 3],
    /// The bolts or thrusts left in their arm for this run.
    pub arm_left: u8,
    /// What they carry of the Merchant's wares, in the order of `Ware`, and
    /// the HELLER they have spent on them.
    pub wares: [u8; 4],
    pub spent: u64,
    /// What the Usurer's Lash and the Brimstone Blade have added to what
    /// they owe, blow by blow.
    pub charged: u64,
    /// How many of each ware they brought from town. No more than that
    /// goes back into their bag.
    pub packed: [u8; 4],
    /// The HELLER they have put on other heroes' heads while they stood,
    /// and what they put on the head of whoever struck them down.
    pub pledged: u64,
    pub revenge: u64,
    pub deeds: Deeds,
    pub bump: u8,
}

impl PlayerState {
    pub fn new(
        run: Pubkey,
        wallet: Pubkey,
        session: Pubkey,
        rent_payer: Pubkey,
        seat: u8,
        hero: Hero,
        bump: u8,
    ) -> Self {
        PlayerState {
            run,
            wallet,
            session,
            rent_payer,
            seat,
            hero,
            x: 0,
            y: 0,
            last_action: 0,
            next_action_slot: 0,
            heller: 0,
            loot: [0; GOODS],
            thrown: 0,
            borrowed: 0,
            borrowed_at_slot: 0,
            fragments: [0; 3],
            potions: [0; 3],
            bottles: [0; 3],
            hasted_until_slot: 0,
            strong_until_slot: 0,
            next_heart_slot: 0,
            ability_slot: 0,
            chest_slot: 0,
            chest_wounds: 0,
            find: Gear::None,
            worn: [Gear::None; 3],
            arm_left: 0,
            wares: [0; 4],
            spent: 0,
            charged: 0,
            packed: [0; 4],
            pledged: 0,
            revenge: 0,
            deeds: Deeds::default(),
            left_at_slot: 0,
            gate_sale: 0,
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

    /// What goes back into their bag: everything if the run was called off
    /// before it began, and otherwise what a hero who got out through the
    /// gate has left of what they brought. The writ is left while it has
    /// not saved them, and the Tollkeeper's token was used at the gate.
    pub fn brings_back(&self, run: &Run, monsters: &Monsters) -> ([u8; 3], [u8; 4]) {
        if run.ends_at_slot == 0 {
            return (self.bottles, self.packed);
        }
        if self.left_at_slot == 0 {
            return ([0; 3], [0; 4]);
        }
        let mut wares = [0; 4];
        for (i, back) in wares.iter_mut().enumerate() {
            *back = self.wares[i].min(self.packed[i]);
        }
        wares[Ware::Writ as usize] =
            self.packed[Ware::Writ as usize].min(monsters.writs[self.seat as usize] as u8);
        wares[Ware::Token as usize] = 0;
        (self.bottles, wares)
    }

    /// Whether they have earned a pawn ticket: only what a hero gets out
    /// with is theirs.
    pub fn ticket_due(&self) -> bool {
        self.find != Gear::None && self.left_at_slot != 0
    }

    pub fn wears(&self, gear: Gear) -> bool {
        self.worn.contains(&gear)
    }

    /// Takes up what a chest held or a master left. An arm goes into the
    /// hand where it is found, if the hand is free.
    pub fn take_up(&mut self, found: Gear) {
        self.find = found;
        let (_, a_run) = found.charges();
        if a_run > 0 && self.worn[2] == Gear::None {
            self.worn[2] = found;
            self.arm_left = a_run;
        }
    }

    /// Whether the Brimstone Blade is in hand with a blow left in it.
    pub fn has_blade(&self) -> bool {
        self.worn[2] == Gear::Blade && self.arm_left > 0
    }

    /// How much further off than another hero a monster notices them, in
    /// tiles: the ring gleams, the purse does not clink.
    pub fn glow(&self) -> i8 {
        match self.worn[0] {
            Gear::Ring => GLOW_TILES,
            Gear::Purse => -GLOW_TILES,
            _ => 0,
        }
    }

    /// A hero can only do something while they are in the dungeon and alive.
    pub fn check_present(&self, monsters: &Monsters) -> Result<()> {
        require!(self.left_at_slot == 0, PawnError::Gone);
        require!(!monsters.is_dead(self.seat), PawnError::Dead);
        Ok(())
    }

    /// Checks that this player may act now and books the time it takes.
    pub fn spend(&mut self, monsters: &Monsters, number: u32, slot: u64, cost: u64) -> Result<()> {
        self.check_present(monsters)?;
        require!(number > self.last_action, PawnError::OldAction);
        require!(
            slot + EARLY_SLOTS >= self.next_action_slot,
            PawnError::TooSoon
        );
        self.last_action = number;
        self.next_action_slot = self.next_action_slot.max(slot) + cost;
        // Whoever does anything else lets go of the chest they were at.
        self.chest_slot = 0;
        Ok(())
    }

    /// Takes the one loan of a run. From now on the hero's kills pay as if
    /// the loan were part of the purse, and the debt grows.
    pub fn borrow(&mut self, limit: u64, amount: u64, slot: u64) -> Result<()> {
        require!(self.borrowed == 0, PawnError::InDebt);
        require!(amount > 0 && amount <= limit, PawnError::BadLoan);
        self.borrowed = amount;
        self.borrowed_at_slot = slot;
        Ok(())
    }

    /// What the Usurer kept back from the loan.
    pub fn loan_fee(&self) -> u64 {
        self.borrowed * LOAN_FEE_PERCENT / 100
    }

    /// The loan and the interest it has gathered by `slot`.
    pub fn debt_at(&self, slot: u64) -> u64 {
        let slots = slot.saturating_sub(self.borrowed_at_slot);
        let interest =
            self.borrowed * slots * INTEREST_BPS_PER_SECOND / (10_000 * SLOTS_PER_SECOND);
        self.borrowed + interest
    }

    /// Walks one tile. Walls, chests and monsters are in the way, other
    /// players are not.
    pub fn step(
        &mut self,
        map: &Map,
        monsters: &Monsters,
        direction: Direction,
        number: u32,
        slot: u64,
    ) -> Result<()> {
        let hasted = slot < self.hasted_until_slot;
        let cost = if hasted { HASTE_STEP_SLOTS } else { STEP_SLOTS };
        // The Mintmaster's hammer is heavy in the hand.
        let heavy = self.worn[2] == Gear::Hammer && self.arm_left > 0;
        let cost = cost * (100 + heavy as u64 * HAMMER_SLOW_PERCENT) / 100;
        self.spend(monsters, number, slot, cost)?;
        let (x, y) = direction.from(self.x, self.y);
        require!(
            !monsters.is_solid(map, x, y) && monsters.at(x, y).is_none(),
            PawnError::Blocked
        );
        (self.x, self.y) = (x, y);
        Ok(())
    }
}
