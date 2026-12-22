//! The monsters of a run and what they do to its players: Gilded Slimes,
//! which wander about their lairs, hop after the nearest player and pounce,
//! and wake again after they die, the Hoarder, a fat one that shows up once
//! a minute, Pinchbats, which fly off with a hero's coins, Safebacks, which
//! no blow hurts from the front, the Mintmaster, who wakes at his press once
//! in a run, the imps the Usurer sends after those who owe him once he has
//! called his loans in, and the Usurer himself, who comes for whoever's debt
//! has crossed the red line, and his hounds, which he looses on everyone
//! still inside when time is up. Blackwood has a pack of its own: Werewolves,
//! which charge, Thornlings, which spit thorns down a line, Will-o'-wisps,
//! which steal like the bats, and the Alpha in the Mintmaster's place. In
//! the Dragon's Hoard it is Wyrmlings, which breathe fire down a line, Gold
//! Golems, which pound the floor in a cross, Armoured Imps, which hook a
//! purse from afar, and the Dragon. The chests of a run are kept here too,
//! and what the heroes' abilities do to the monsters.

use std::cmp::Ordering::{Equal, Greater, Less};

use anchor_lang::prelude::*;

use crate::{
    constants::*,
    dice::Dice,
    error::PawnError,
    map::Map,
    market::{Good, Market, GOODS},
    state::{Direction, Dungeon, Gear, PlayerState, Potion, RoomSize, Run},
};

#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace,
)]
pub enum Kind {
    #[default]
    Slime,
    Hoarder,
    Pinchbat,
    Safeback,
    Imp,
    Mintmaster,
    Werewolf,
    Thornling,
    Wisp,
    Alpha,
    Wyrmling,
    Golem,
    Armoured,
    Dragon,
    Bot,
    Hound,
}

/// The first of the places in the list kept for the hounds, at its end.
pub const HOUNDS: usize = MAX_MONSTERS - MAX_HOUNDS as usize;

/// The Hoarder's place in the list, just before theirs.
pub const HOARDER: usize = HOUNDS - 1;

/// The places in the list kept for the imps, one for each seat, just
/// before the Hoarder's.
pub const IMPS: usize = HOARDER - MAX_SEATS;

/// The place in the list of the dungeon's master, just before theirs.
pub const MASTER: usize = IMPS - 1;

impl Kind {
    /// What wakes in place `i` of a map's pack. Under the Old Mint most are
    /// slimes, and the last places belong to a few Pinchbats and, after
    /// them, Safebacks. The other dungeons have no slimes: Blackwood is
    /// mostly Thornlings, with a few Werewolves and Will-o'-wisps, and the
    /// Hoard is Armoured Imps, Gold Golems and Wyrmlings.
    /// The extra ones of the surge are the kind a dungeon has most of.
    fn of(dungeon: Dungeon, map: &Map, i: usize) -> Kind {
        let (pack, few) = (map.slimes(), map.slimes() / PACK_SHARE);
        let group = match i < pack {
            true => (pack - 1 - i) / few,
            false => usize::MAX,
        };
        match (dungeon, group) {
            (Dungeon::OldMint, 0) => Kind::Safeback,
            (Dungeon::OldMint, 1) => Kind::Pinchbat,
            (Dungeon::OldMint, _) => Kind::Slime,
            (Dungeon::Blackwood, 0) => Kind::Wisp,
            (Dungeon::Blackwood, 3 | 4) => Kind::Werewolf,
            (Dungeon::Blackwood, _) => Kind::Thornling,
            (Dungeon::Hoard, 0 | 4 | 6) => Kind::Armoured,
            (Dungeon::Hoard, 1 | 5) => Kind::Golem,
            (Dungeon::Hoard, _) => Kind::Wyrmling,
        }
    }

    /// Who wakes once in a run of a dungeon, after its gate has opened.
    fn master(dungeon: Dungeon) -> Kind {
        match dungeon {
            Dungeon::OldMint => Kind::Mintmaster,
            Dungeon::Blackwood => Kind::Alpha,
            Dungeon::Hoard => Kind::Dragon,
        }
    }

    /// What it leaves for the Merchant. The common kinds and the masters
    /// leave dust, the armoured ones plate, and what flies leaves feathers.
    pub fn good(self) -> Good {
        match self {
            Kind::Safeback | Kind::Werewolf | Kind::Armoured => Good::Plate,
            Kind::Pinchbat | Kind::Wisp | Kind::Wyrmling => Good::Feather,
            _ => Good::Dust,
        }
    }

    fn is_master(self) -> bool {
        matches!(self, Kind::Mintmaster | Kind::Alpha | Kind::Dragon)
    }

    /// Whether it may stand right beside the gate, so that a hero waiting
    /// there is not safe from it: a bot, an imp, a thief, all of which can
    /// be killed. Whatever leaps or shoots reaches the gate from further
    /// off, and a hound must never be able to wall a hero out.
    fn reaches_the_gate(self) -> bool {
        self.steals() || matches!(self, Kind::Bot | Kind::Imp)
    }

    /// Whether it goes for a hero's purse and not for their health.
    fn steals(self) -> bool {
        matches!(self, Kind::Pinchbat | Kind::Wisp | Kind::Armoured)
    }

    fn health(self, room: RoomSize) -> u8 {
        match self {
            Kind::Slime => SLIME_HEALTH,
            Kind::Hoarder => HOARDER_HEALTH,
            Kind::Pinchbat => PINCHBAT_HEALTH,
            Kind::Safeback => SAFEBACK_HEALTH,
            Kind::Imp => IMP_HEALTH,
            Kind::Werewolf => WEREWOLF_HEALTH,
            Kind::Thornling => THORNLING_HEALTH,
            Kind::Wisp => WISP_HEALTH,
            Kind::Wyrmling => WYRMLING_HEALTH,
            Kind::Golem => GOLEM_HEALTH,
            Kind::Armoured => ARMOURED_HEALTH,
            Kind::Bot => BOT_HEALTH,
            Kind::Hound => HOUND_HEALTH,
            Kind::Mintmaster | Kind::Alpha | Kind::Dragon => room.master_health(),
        }
    }

    /// How many steps away it notices a player.
    fn sight(self) -> u8 {
        match self {
            Kind::Slime | Kind::Hoarder => SLIME_SIGHT,
            Kind::Pinchbat => PINCHBAT_SIGHT,
            Kind::Safeback => SAFEBACK_SIGHT,
            Kind::Imp => IMP_SIGHT,
            Kind::Mintmaster => MINTMASTER_SIGHT,
            Kind::Werewolf => WEREWOLF_SIGHT,
            Kind::Thornling => THORNLING_SIGHT,
            Kind::Wisp => WISP_SIGHT,
            Kind::Alpha => ALPHA_SIGHT,
            Kind::Wyrmling => WYRMLING_SIGHT,
            Kind::Golem => GOLEM_SIGHT,
            Kind::Armoured => ARMOURED_SIGHT,
            Kind::Dragon => DRAGON_SIGHT,
            Kind::Bot => BOT_SIGHT,
            Kind::Hound => HOUND_SIGHT,
        }
    }

    /// The warning before it strikes, in ticks. It is shorter for the
    /// wolves while the moon is up.
    fn windup_ticks(self, room: RoomSize, moon: bool) -> u8 {
        match self {
            Kind::Slime | Kind::Hoarder => room.windup_ticks(),
            Kind::Pinchbat | Kind::Thornling | Kind::Wisp => SLIME_WINDUP_TICKS,
            Kind::Wyrmling | Kind::Armoured => SLIME_WINDUP_TICKS,
            Kind::Golem => GOLEM_WINDUP_TICKS,
            Kind::Dragon => DRAGON_WINDUP_TICKS,
            Kind::Safeback => SAFEBACK_WINDUP_TICKS,
            Kind::Imp => IMP_WINDUP_TICKS,
            Kind::Mintmaster => MINTMASTER_WINDUP_TICKS,
            Kind::Werewolf | Kind::Alpha if moon => ENRAGED_WINDUP_TICKS,
            Kind::Werewolf | Kind::Alpha => WEREWOLF_WINDUP_TICKS,
            Kind::Bot => BOT_WINDUP_TICKS,
            Kind::Hound => HOUND_WINDUP_TICKS,
        }
    }

    /// The big ones shake off whatever a hero's ability would do to them,
    /// short of the blow itself.
    fn is_boss(self) -> bool {
        self == Kind::Hoarder || self.is_master()
    }

    /// Whether it comes on after whoever it is after while it still rests.
    fn chases_while_it_rests(self) -> bool {
        !(matches!(self, Kind::Safeback | Kind::Imp) || self.is_master())
    }

    /// How long it sits still after it has struck, hit or miss.
    fn rest_ticks(self, moon: bool) -> u8 {
        match self {
            Kind::Slime | Kind::Hoarder => SLIME_REST_TICKS,
            Kind::Pinchbat => PINCHBAT_REST_TICKS,
            Kind::Safeback => SAFEBACK_REST_TICKS,
            Kind::Imp => IMP_REST_TICKS,
            Kind::Mintmaster => MINTMASTER_REST_TICKS,
            Kind::Werewolf if moon => ENRAGED_REST_TICKS,
            Kind::Werewolf => WEREWOLF_REST_TICKS,
            Kind::Thornling => THORNLING_REST_TICKS,
            Kind::Wisp => WISP_REST_TICKS,
            Kind::Alpha => ALPHA_REST_TICKS,
            Kind::Wyrmling => WYRMLING_REST_TICKS,
            Kind::Golem => GOLEM_REST_TICKS,
            Kind::Armoured => ARMOURED_REST_TICKS,
            Kind::Dragon => DRAGON_REST_TICKS,
            Kind::Bot => BOT_REST_TICKS,
            Kind::Hound => HOUND_REST_TICKS,
        }
    }

    /// How far it leaps at a hero in a straight line, and what the blow
    /// costs whoever is in its way.
    fn leap(self) -> (u8, u16) {
        match self {
            Kind::Werewolf => (WEREWOLF_REACH, WEREWOLF_HIT),
            Kind::Alpha => (ALPHA_REACH, ALPHA_HIT),
            Kind::Hound => (HOUND_REACH, HOUND_HIT),
            _ => (SLIME_REACH, SLIME_HIT),
        }
    }

    /// How many ticks lie between two steps of one that wanders, and how
    /// far from where it rose that takes it.
    fn wanders(self) -> (u32, u8) {
        match self {
            Kind::Bot => (BOT_ROAM_TICKS, BOT_LEASH),
            _ => (ROAM_TICKS, ROAM_LEASH),
        }
    }

    /// How far down a line it strikes from where it stands, for those that
    /// do not leap: a thorn, a breath of fire, a hook, a fist on the floor.
    fn reach(self) -> u8 {
        match self {
            Kind::Thornling => THORNLING_REACH,
            Kind::Wyrmling => WYRMLING_REACH,
            Kind::Golem => GOLEM_REACH,
            Kind::Armoured => HOOK_REACH,
            Kind::Dragon => DRAGON_REACH,
            _ => 1,
        }
    }
}

/// A swing as it lands on a monster.
#[derive(Clone, Copy)]
pub struct Swing {
    pub direction: Direction,
    /// The health it takes.
    pub power: u8,
    /// The tiles it throws back a monster that lives.
    pub push: u8,
}

/// What a swing did to a monster.
pub struct Blow {
    pub killed: bool,
    /// Whether the kill leaves its killer anything. An imp leaves nothing:
    /// it dies at a touch and keeps coming, and must not be worth hunting.
    pub pays: bool,
    /// The fragment it left behind, by what its colour brews.
    pub fragment: Option<Potion>,
    /// The health it took off the dungeon's master, each point of which
    /// knocks dust off him. Zero for any other monster.
    pub knocked: u8,
}

/// What a hero's ability has done to a monster for a while.
#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace,
)]
pub enum Spell {
    /// Oswin's frost: it moves half as fast.
    #[default]
    Slowed,
    /// Sylvae's vines: it does nothing at all.
    Held,
    /// Pell's pipes: it runs from the heroes and strikes at nobody.
    Scared,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Monster {
    pub kind: Kind,
    pub x: u8,
    pub y: u8,
    /// Hits it can still take. Zero means dead, or a slot never used.
    pub health: u8,
    /// Ticks until its wind-up is over, or until it has rested after a
    /// pounce or shaken off a hit. For a dead one, until it wakes again.
    pub wait: u8,
    /// Set while it winds up: the direction it will pounce in.
    pub aim: Option<Direction>,
    /// The tile it rose on, which it wanders about while nobody is in sight.
    /// None for one that stays where it is, as the Hoarder does. A hound
    /// wanders nowhere: it keeps here how far it has strayed from its prey,
    /// see `HOUND_LOST`.
    pub home: Option<[u8; 2]>,
    /// The way it looks. A Safeback's shell covers it from there.
    pub facing: Direction,
    /// The seat whose coins a Pinchbat, a Will-o'-wisp or an Armoured Imp
    /// holds: see `Monsters::stolen`.
    pub robbed: Option<u8>,
    /// What it is under, for as many ticks as `spell_ticks` says.
    pub spell: Spell,
    pub spell_ticks: u8,
}

impl Monster {
    /// Whether it stands on a tile. The Dragon fills the eight around his
    /// own as well, so a blow at any of them is a blow at him.
    pub fn covers(&self, x: u8, y: u8) -> bool {
        let girth = if self.kind == Kind::Dragon { 1 } else { 0 };
        self.x.abs_diff(x) <= girth && self.y.abs_diff(y) <= girth
    }

    fn wakes(kind: Kind, (x, y): (u8, u8), room: RoomSize) -> Monster {
        Monster {
            kind,
            x,
            y,
            health: kind.health(room),
            home: (!matches!(kind, Kind::Hoarder | Kind::Dragon | Kind::Hound)).then_some([x, y]),
            ..Default::default()
        }
    }

    fn under(self) -> Option<Spell> {
        (self.spell_ticks > 0).then_some(self.spell)
    }
}

/// Mags's false purse, where it lies and until which tick it fools anyone.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Lure {
    pub x: u8,
    pub y: u8,
    pub until: u32,
}

/// The Usurer out collecting. He goes straight for his prey, through walls
/// and slimes alike.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Collector {
    pub x: u8,
    pub y: u8,
    /// The seat he is after. None while he has nobody to collect from.
    pub prey: Option<u8>,
    /// Ticks until he takes his next step.
    pub wait: u8,
    /// Ticks until he gives this chase up.
    pub left: u8,
    /// How often his prey has thrown coins in his way in this chase.
    pub throws: u8,
}

/// A chest of this run. Nothing walks through one, open or shut.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Chest {
    pub x: u8,
    pub y: u8,
    pub open: bool,
}

/// Written by ticks and by attacks, never by a player walking, so walking
/// stays as fast as the rollup.
#[account]
#[derive(InitSpace)]
pub struct Monsters {
    pub run: Pubkey,
    /// Ticks played so far.
    pub ticks: u32,
    pub list: [Monster; MAX_MONSTERS],
    /// The tick at which the dungeon's master wakes, set as the gate opens.
    /// Zero until then, and again once he has.
    pub master_at: u32,
    /// The tick at which the moon rises over Blackwood. Zero elsewhere.
    pub moon_at: u32,
    /// The chests the dice put out. A place never used is at (0, 0), in the
    /// wall.
    pub chests: [Chest; MAX_CHESTS],
    /// The hit ledger: damage each seat has taken, in tenths of a heart. It
    /// lives here because a tick may not write to a player's own account.
    pub damage: [u16; MAX_SEATS],
    /// The damage each seat's hero can take, set as the room goes down.
    pub health: [u16; MAX_SEATS],
    /// The HELLER a Pinchbat, a Will-o'-wisp or an Armoured Imp holds of
    /// each seat's hero. Only one ever holds a hero's coins, and they are
    /// theirs again when it dies.
    pub stolen: [u64; MAX_SEATS],
    /// How many ticks had been played when each seat's hero fell. Zero for
    /// the living: nothing attacks in the first ticks.
    pub fell_at: [u32; MAX_SEATS],
    pub usurer: Collector,
    /// What he took of each seat's hero when their debt reached the red
    /// line. It settles the debt: from then on they owe him nothing.
    pub collected: [u64; MAX_SEATS],
    /// The seats he has been after since, caught or not.
    pub chased: [bool; MAX_SEATS],
    /// The collection fees his imps have taken of each seat's hero.
    pub fees: [u64; MAX_SEATS],
    /// For each seat whose hero fell to another hero, the seat that struck
    /// them down.
    pub slain_by: [Option<u8>; MAX_SEATS],
    /// The HELLER on each seat's head, for whoever strikes its hero down.
    pub bounties: [u64; MAX_SEATS],
    /// The tick until which no monster's blow lands on each seat's hero:
    /// Garrick behind his shield, Wren in her dash.
    pub guarded_until: [u32; MAX_SEATS],
    /// The tick until which each seat's hero reels from a hero's blow or a
    /// bot's, and cannot swing.
    pub reeling_until: [u32; MAX_SEATS],
    /// What one chest of this run holds to wear, if any, and how many
    /// chests are opened before the one that has it. It is no chest's own,
    /// so there is no place to race to for whoever reads this.
    pub find: Gear,
    pub opened_before: u8,
    /// What the dungeon's master leaves whoever strikes the last blow: his
    /// trophy, or in some runs his arm. The oracle's draw decides this too.
    pub leaves: Gear,
    /// How many waves of his hounds the Usurer has loosed since time was up.
    pub hounds: u8,
    /// The seats whose hero carries a Writ of Reprieve that has not burned
    /// up yet. It is kept here because the blow it stops lands in a tick.
    pub writs: [bool; MAX_SEATS],
    /// The tick until which no monster notices each seat's hero, after a
    /// shade draught.
    pub shaded_until: [u32; MAX_SEATS],
    /// The last false purse thrown. A new one takes the place of the old.
    pub lure: Lure,
    /// The Merchant's prices live here too, one market to a good: see
    /// `Market`. And the last wave in which the oracle was asked for marks.
    pub markets: [Market; GOODS],
    pub tide_asked: u32,
    /// What the monsters of this run have still to leave, of all goods
    /// together and at par.
    pub loot_left: u64,
    /// Picks where the dead wake, and goes into what a kill leaves. The
    /// oracle starts it afresh with every mark of the tide.
    pub dice: Dice,
    pub bump: u8,
}

/// A run's players in seat order, as `PlayerState::load_all` returns them.
type Players<'a, 'info> = &'a [Account<'info, PlayerState>];

impl Monsters {
    /// Wakes the pack of the map, each in a lair of its own. The first of
    /// them take the lair nearest to where each hero comes down, so nobody
    /// starts with nothing to fight, and the dice pick the rest. They pick
    /// where the chests stand too.
    pub fn place(&mut self, run: &Run, dice: &mut Dice) {
        let map = Map::of(run);
        let mut lairs = map.lairs().to_vec();
        let mut seated = (0..run.room.seats()).filter(|seat| run.seats[*seat] != Pubkey::default());
        for (i, monster) in self.list[..map.slimes()].iter_mut().enumerate() {
            let picked = match seated.next() {
                Some(seat) => {
                    let (x, y) = map.spawn(seat);
                    let gap =
                        |lair: &(u8, u8)| lair.0.abs_diff(x) as u16 + lair.1.abs_diff(y) as u16;
                    (0..lairs.len())
                        .min_by_key(|l| gap(&lairs[*l]))
                        .unwrap_or(0)
                }
                None => dice.below(lairs.len() as u64) as usize,
            };
            let lair = lairs.swap_remove(picked);
            *monster = Monster::wakes(Kind::of(run.dungeon, map, i), lair, run.room);
        }
        let mut spots = map.chest_spots().to_vec();
        for chest in &mut self.chests[..map.chests()] {
            let (x, y) = spots.swap_remove(dice.below(spots.len() as u64) as usize);
            *chest = Chest { x, y, open: false };
        }
        // A seat the lobby closed with nobody in belongs to a bot. It stands
        // where that seat's hero would have, in the place the list keeps for
        // the seat's imp: a bot never borrows, so no imp ever comes for it.
        // It carries no purse, and struck down it pays what any monster
        // does and stays down.
        for seat in 0..run.room.seats() {
            if run.seats[seat] == Pubkey::default() {
                self.list[IMPS + seat] = Monster::wakes(Kind::Bot, map.spawn(seat), run.room);
            }
        }
        // What can be worn has a price outside the run, so the oracle's
        // draw decides it here, and no blow or lock picked later can.
        if dice.below(100) < FIND_PERCENT {
            self.opened_before = dice.below(map.chests() as u64) as u8;
            let gear = dice.below(Gear::FOUND.len() as u64) as usize;
            self.find = Gear::FOUND[gear];
        }
        self.leaves = match run.dungeon.arm() {
            Some(arm) if dice.below(100) < MASTER_ARM_PERCENT => arm,
            _ => run.dungeon.trophy(),
        };
        // The moon rises once over Blackwood, no sooner than a quarter into
        // the run, and has set again before time is up.
        self.moon_at = match run.dungeon {
            Dungeon::OldMint | Dungeon::Hoard => 0,
            Dungeon::Blackwood => {
                let ticks = (run.room.run_slots() / TICK_SLOTS) as u32;
                let within = ticks - ticks / 4 - MOON_TICKS;
                ticks / 4 + dice.below(within as u64) as u32
            }
        };
    }

    /// Whether the moon stands over the run.
    pub fn moon_is_up(&self) -> bool {
        self.moon_at != 0 && (self.moon_at..self.moon_at + MOON_TICKS).contains(&self.ticks)
    }

    /// What the chest a hero has just opened holds for them to wear. One
    /// who carries a find already leaves it for the next to open a chest.
    pub fn take_find(&mut self, carries: Gear) -> Gear {
        if self.opened_before > 0 {
            self.opened_before -= 1;
            return Gear::None;
        }
        if carries != Gear::None {
            return Gear::None;
        }
        std::mem::take(&mut self.find)
    }

    pub fn is_dead(&self, seat: u8) -> bool {
        self.damage[seat as usize] >= self.health[seat as usize]
    }

    /// Whether a player is no longer in the dungeon: fallen, or out through the gate.
    pub fn is_out(&self, player: &PlayerState) -> bool {
        player.left_at_slot != 0 || self.is_dead(player.seat)
    }

    /// The living monster on a tile.
    pub fn at(&self, x: u8, y: u8) -> Option<usize> {
        // Only the Dragon fills more than his own tile, and he has the
        // master's place in the list.
        let master = &self.list[MASTER];
        if master.health > 0 && master.covers(x, y) {
            return Some(MASTER);
        }
        self.list
            .iter()
            .position(|m| m.health > 0 && (m.x, m.y) == (x, y))
    }

    /// Whether monster `i` is winding up to pounce some other way than at
    /// whoever strikes it in `direction`: it does not see the blow coming.
    pub fn looks_away(&self, i: usize, direction: Direction) -> bool {
        self.list[i]
            .aim
            .is_some_and(|aim| aim != direction.opposite())
    }

    /// The player on a tile, if they are still in the dungeon.
    pub fn player_at<'a, 'info>(
        &self,
        players: Players<'a, 'info>,
        x: u8,
        y: u8,
    ) -> Option<&'a Account<'info, PlayerState>> {
        players
            .iter()
            .find(|p| (p.x, p.y) == (x, y) && !self.is_out(p))
    }

    /// Whether nothing can stand on a tile: it is wall, a chest is on it,
    /// or the dungeon's master lies there asleep. Only a place for a chest
    /// is worth a look through the chests.
    pub fn is_solid(&self, map: &Map, x: u8, y: u8) -> bool {
        match map.tile(x, y) {
            None | Some(b'#') => true,
            Some(b'c') => self.chests.iter().any(|c| (c.x, c.y) == (x, y)),
            Some(b'p' | b'P') => !self.list[MASTER].kind.is_master(),
            _ => false,
        }
    }

    /// Whether no monster's blow lands on a seat's hero right now.
    pub fn is_guarded(&self, seat: u8) -> bool {
        self.ticks < self.guarded_until[seat as usize]
    }

    /// Whether a seat's hero still reels from a blow, and cannot swing.
    pub fn is_reeling(&self, seat: u8) -> bool {
        self.ticks < self.reeling_until[seat as usize]
    }

    /// Leaves a seat's hero reeling, unless they have only just got over
    /// the last blow that did.
    fn reel(&mut self, seat: u8) {
        let until = self.reeling_until[seat as usize];
        if until == 0 || self.ticks >= until + REEL_SPARED_TICKS {
            self.reeling_until[seat as usize] = self.ticks + REEL_TICKS;
        }
    }

    /// Keeps the monsters' blows off a seat's hero for a moment.
    pub fn guard(&mut self, seat: u8) {
        self.guarded_until[seat as usize] = self.ticks + GUARD_TICKS;
    }

    /// Puts monster `i` under a spell, unless it is too big for one.
    /// Whatever it was winding up for, a scared one forgets.
    pub fn cast(&mut self, i: usize, spell: Spell, ticks: u8) {
        let monster = &mut self.list[i];
        if monster.kind.is_boss() {
            return;
        }
        (monster.spell, monster.spell_ticks) = (spell, ticks);
        if spell == Spell::Scared {
            monster.aim = None;
        }
    }

    /// The living monsters within so many steps of a tile.
    pub fn within(&self, (x, y): (u8, u8), steps: u8) -> Vec<usize> {
        let near = |m: &Monster| m.health > 0 && m.x.abs_diff(x) + m.y.abs_diff(y) <= steps;
        (0..MAX_MONSTERS).filter(|&i| near(&self.list[i])).collect()
    }

    /// Where a hero ends who runs so many tiles in one go: wherever a wall,
    /// a chest or a monster stops them.
    pub fn dash(&self, map: &Map, from: (u8, u8), direction: Direction, tiles: u8) -> (u8, u8) {
        let mut at = from;
        for _ in 0..tiles {
            let (x, y) = direction.from(at.0, at.1);
            if self.is_solid(map, x, y) || self.at(x, y).is_some() {
                break;
            }
            at = (x, y);
        }
        at
    }

    /// The tiles a hero could walk to in so many steps, their own among
    /// them. Monsters are in the way, as they are for a step.
    pub fn walkable(&self, map: &Map, from: (u8, u8), steps: u8) -> Vec<(u8, u8)> {
        // A square around the hero, in which whatever is in the way counts
        // as seen from the start.
        let (side, reach) = (2 * steps as usize + 1, steps as i16);
        let cell = |x: u8, y: u8| {
            let (dx, dy) = (
                x as i16 - from.0 as i16 + reach,
                y as i16 - from.1 as i16 + reach,
            );
            let inside = (0..side as i16).contains(&dx) && (0..side as i16).contains(&dy);
            inside.then(|| dy as usize * side + dx as usize)
        };
        let mut seen = vec![false; side * side];
        for monster in self.list.iter().filter(|m| m.health > 0) {
            if let Some(at) = cell(monster.x, monster.y) {
                seen[at] = true;
            }
        }
        seen[side * side / 2] = true;

        let mut tiles = vec![from];
        let mut edge = 0;
        for _ in 0..steps {
            let reached = tiles.len();
            for at in edge..reached {
                for direction in Direction::ALL {
                    let (x, y) = direction.from(tiles[at].0, tiles[at].1);
                    let Some(at) = cell(x, y) else { continue };
                    if !seen[at] && !self.is_solid(map, x, y) {
                        tiles.push((x, y));
                    }
                    seen[at] = true;
                }
            }
            edge = reached;
        }
        tiles
    }

    /// The shut chest next to a tile.
    pub fn shut_chest(&mut self, x: u8, y: u8) -> Result<&mut Chest> {
        let beside = |c: &&mut Chest| !c.open && c.x.abs_diff(x) + c.y.abs_diff(y) == 1;
        let chest = self.chests.iter_mut().find(beside);
        Ok(chest.ok_or(PawnError::NoChest)?)
    }

    /// Whether a monster of a kind may step on a tile. None stands where a
    /// hero leaves from.
    fn is_free(&self, map: &Map, players: Players, kind: Kind, x: u8, y: u8) -> bool {
        let kept_off = match kind.reaches_the_gate() {
            true => map.at_gate(x, y),
            false => map.by_gate(x, y),
        };
        !self.is_solid(map, x, y)
            && !kept_off
            && self.at(x, y).is_none()
            && self.player_at(players, x, y).is_none()
    }

    /// Whether a hero still owes the Usurer: they borrowed, and he has not
    /// collected.
    fn owes(&self, player: &PlayerState) -> bool {
        player.borrowed > 0 && self.collected[player.seat as usize] == 0
    }

    /// Plays the ticks that are due. Calling this late or twice does no harm.
    pub fn catch_up(&mut self, run: &Run, players: Players, due: u32) {
        let map = Map::of(run);
        let until = due.min(self.ticks + MAX_TICKS_PER_CALL);
        while self.ticks < until {
            self.wake(run, map, players);
            if self.ticks >= CALM_TICKS {
                for i in 0..MAX_MONSTERS {
                    self.act(run, map, players, i);
                }
            }
            self.scald(map, players);
            self.collect(run, map, players);
            self.ticks += 1;
        }
    }

    /// Molten gold and lava cost whoever stands in them a little health
    /// with every tick.
    fn scald(&mut self, map: &Map, players: Players) {
        for player in players {
            if map.burns(player.x, player.y) && !self.is_out(player) {
                self.wound(player.seat, SCALD_HIT);
            }
        }
    }

    /// The Usurer's turn. A debt that has reached the red line he settles on
    /// the spot, out of what the hero carries. He never takes more than the
    /// line's share of it, however far a call has thrown the debt past the
    /// line: the rest he writes off, and what is left is theirs. Then he
    /// comes for them in person, one debtor at a time: whoever he reaches
    /// before his time is up falls as if a monster had struck them down.
    fn collect(&mut self, run: &Run, map: &Map, players: Players) {
        let slot = run.slot_of_tick(self.ticks + 1);
        for player in players {
            if !self.is_out(player) && run.is_over_the_line(player, self, slot) {
                let most = run.carried(player, self) * LIQUIDATION_PERCENT / 100;
                self.collected[player.seat as usize] = run.debt(player, self, slot).min(most);
            }
        }

        let mut usurer = self.usurer;
        let inside = |seat: u8| players.iter().find(|p| p.seat == seat && !self.is_out(p));
        let Some(prey) = usurer.prey.filter(|_| usurer.left > 0).and_then(inside) else {
            // That chase is over. The next is whoever he has settled with
            // and not yet been after: of those, the one nearest to a stall
            // of his. He starts from that stall and gloats before he sets off.
            if let Some(seat) = usurer.prey.take() {
                self.chased[seat as usize] = true;
            }
            let due = players.iter().filter(|p| {
                let seat = p.seat as usize;
                self.collected[seat] > 0 && !self.chased[seat] && !self.is_out(p)
            });
            let from_stalls = due.flat_map(|p| map.stalls().iter().map(move |&stall| (p, stall)));
            let gap = |&(p, (x, y)): &(&Account<PlayerState>, (u8, u8))| {
                x.abs_diff(p.x) + y.abs_diff(p.y)
            };
            if let Some((prey, (x, y))) = from_stalls.min_by_key(gap) {
                usurer = Collector {
                    x,
                    y,
                    prey: Some(prey.seat),
                    wait: USURER_WARNING_TICKS,
                    left: USURER_WARNING_TICKS + COLLECTION_TICKS,
                    throws: 0,
                };
            }
            self.usurer = usurer;
            return;
        };

        usurer.left -= 1;
        usurer.wait = usurer.wait.saturating_sub(1);
        if usurer.wait == 0 {
            usurer.wait = USURER_STEP_TICKS;
            let (dx, dy) = (usurer.x.abs_diff(prey.x), usurer.y.abs_diff(prey.y));
            if dx + dy > 1 {
                if dx >= dy {
                    usurer.x = if prey.x > usurer.x {
                        usurer.x + 1
                    } else {
                        usurer.x - 1
                    };
                } else {
                    usurer.y = if prey.y > usurer.y {
                        usurer.y + 1
                    } else {
                        usurer.y - 1
                    };
                }
            }
            if usurer.x.abs_diff(prey.x) + usurer.y.abs_diff(prey.y) <= 1 {
                let seat = prey.seat as usize;
                self.damage[seat] = self.health[seat];
                self.fell_at[seat] = self.ticks + 1;
                usurer.left = 0;
            }
        }
        self.usurer = usurer;
    }

    /// One monster's turn. It strikes when its wind-up is over; otherwise
    /// it starts one if a player is in reach, or comes closer. After it has
    /// struck and rested it can wind up again. With nobody in sight it
    /// wanders. A Pinchbat that holds coins keeps away from everyone.
    fn act(&mut self, run: &Run, map: &Map, players: Players, i: usize) {
        let mut monster = self.list[i];
        if monster.health == 0 {
            return;
        }
        let spell = monster.under();
        monster.spell_ticks = monster.spell_ticks.saturating_sub(1);
        if spell == Some(Spell::Held) {
            self.list[i] = monster;
            return;
        }
        monster.wait = monster.wait.saturating_sub(1);
        let ready = monster.wait == 0;
        let kind = monster.kind;
        let moon = self.moon_is_up();
        let laden = monster.robbed.is_some();
        // A scared one runs as a Pinchbat does with its claws full.
        let flees = laden || spell == Some(Spell::Scared);
        let slowed = if spell == Some(Spell::Slowed) { 2 } else { 1 };
        let pace = slowed
            * match kind {
                Kind::Slime | Kind::Hoarder => SLIME_STEP_TICKS,
                _ if laden => LADEN_STEP_TICKS,
                Kind::Pinchbat | Kind::Wisp | Kind::Armoured => PINCHBAT_STEP_TICKS,
                Kind::Safeback => SAFEBACK_STEP_TICKS,
                Kind::Imp => IMP_STEP_TICKS,
                Kind::Mintmaster | Kind::Dragon => MINTMASTER_STEP_TICKS,
                Kind::Werewolf => WEREWOLF_STEP_TICKS,
                Kind::Thornling => THORNLING_STEP_TICKS,
                Kind::Alpha => ALPHA_STEP_TICKS,
                Kind::Wyrmling => WYRMLING_STEP_TICKS,
                Kind::Golem => GOLEM_STEP_TICKS,
                Kind::Bot => BOT_STEP_TICKS,
                Kind::Hound if self.hounds > 1 => FAST_HOUND_STEP_TICKS,
                Kind::Hound => HOUND_STEP_TICKS,
            };
        // The Dragon stays on his gold, whoever he is after.
        let steps = kind != Kind::Dragon && self.ticks.is_multiple_of(pace);
        let purse = (self.lure.x, self.lure.y);
        let fooled = self.ticks < self.lure.until
            && !kind.is_boss()
            && monster.x.abs_diff(purse.0) + monster.y.abs_diff(purse.1) <= PURSE_SIGHT;

        if let Some(direction) = monster.aim {
            if ready {
                match kind {
                    Kind::Slime | Kind::Hoarder | Kind::Werewolf | Kind::Alpha | Kind::Hound => {
                        (monster.x, monster.y) = self.pounce(map, players, monster, direction)
                    }
                    Kind::Bot => self.cut(players, monster, direction),
                    Kind::Pinchbat | Kind::Wisp | Kind::Armoured => {
                        self.pinch(run, map, players, &mut monster, direction)
                    }
                    Kind::Safeback => self.slam(players, monster),
                    Kind::Imp => self.levy(run, players, monster, direction),
                    Kind::Mintmaster => self.stamp(players, monster),
                    Kind::Thornling => self.spit(map, players, monster, direction),
                    Kind::Wyrmling => self.burn(map, players, monster, direction, WYRMLING_HIT),
                    Kind::Golem => self.pound(map, players, monster),
                    Kind::Dragon => self.firestorm(map, players, monster, direction),
                }
                monster.aim = None;
                monster.wait = kind.rest_ticks(moon);
            }
        } else if fooled {
            // It has eyes for nothing but the purse.
            if steps {
                (monster.x, monster.y) = self.approach(map, players, monster, purse);
            }
        } else if let Some(prey) = self.nearest(players, monster) {
            let to = (prey.x, prey.y);
            if kind == Kind::Bot && !flees && self.has_a_nearer_bot(prey, monster) {
                // Another bot has them, and this one walks on.
                self.wander(map, players, &mut monster, i);
            } else if flees {
                if steps {
                    (monster.x, monster.y) = self.flee(map, players, monster, to);
                }
            } else {
                // It turns to whoever it is after, but not while it rests:
                // that is when a hero gets behind a Safeback.
                // A hound looks the way it runs: that is what it goes by at
                // a wall.
                if ready && kind != Kind::Hound {
                    monster.facing = toward((monster.x, monster.y), to);
                }
                match aim(map, monster, to) {
                    Some(direction) if ready => {
                        monster.aim = Some(direction);
                        monster.facing = direction;
                        monster.wait = kind.windup_ticks(run.room, moon);
                    }
                    // A bot does not stand in reach while it rests: it takes
                    // a step back from whoever it struck, and comes in again.
                    Some(_) if kind == Kind::Bot && steps && monster.wait == 1 => {
                        (monster.x, monster.y) = self.flee(map, players, monster, to);
                    }
                    // A wisp walks up to nobody: it is gone, and there at
                    // their side.
                    None if kind == Kind::Wisp => {
                        let side = ready.then(|| self.side_of(map, players, monster, to));
                        if let Some(tile) = side.flatten() {
                            (monster.x, monster.y) = tile;
                            monster.wait = WISP_BLINK_TICKS;
                        }
                    }
                    // A Safeback that rests does not crawl on either, nor
                    // the Mintmaster walk, and an imp stays where its grab
                    // left it: the moment to get away from one, or at it.
                    None if steps && kind == Kind::Hound => {
                        let gap = |(x, y): (u8, u8)| x.abs_diff(to.0) + y.abs_diff(to.1);
                        let was = gap((monster.x, monster.y));
                        ((monster.x, monster.y), monster.facing) =
                            self.hunt(map, players, monster, to);
                        // A step that brings it no nearer is a step along a
                        // wall. After too many of those it has lost them,
                        // and the Usurer sends it out of another lair.
                        // Within a charge of them such a step counts for a
                        // little less: by the gate that is as near as it may
                        // come, and it has to get in line. Still more than a
                        // step nearer takes off, so one that paces to and fro
                        // behind a wall is sent off in the end.
                        let lost = monster.home.map_or(0, |[steps, _]| steps);
                        let near = gap((monster.x, monster.y));
                        let astray = HOUND_ASTRAY - u8::from(near <= HOUND_REACH);
                        let lost = if near < was {
                            lost.saturating_sub(1)
                        } else {
                            // No further than lost: it may wait there for a lair to come free.
                            (lost + astray).min(HOUND_LOST)
                        };
                        monster.home = Some([lost, 0]);
                        if lost >= HOUND_LOST {
                            let mut lairs = self.free_lairs(map, players);
                            lairs.sort_unstable_by_key(|&lair| gap(lair));
                            // Not always the nearest: that may be the one it is lost behind.
                            let near = lairs.len().min(HOUND_LAIRS);
                            if near > 0 {
                                let lair = lairs[self.ticks as usize % near];
                                (monster.x, monster.y, monster.home) = (lair.0, lair.1, None);
                            }
                        }
                    }
                    None if steps && (ready || kind.chases_while_it_rests()) => {
                        (monster.x, monster.y) = self.approach(map, players, monster, to)
                    }
                    _ => {}
                }
            }
        } else {
            self.wander(map, players, &mut monster, i);
        }
        self.list[i] = monster;
    }

    /// The turn of one with nobody to go after, if it has a home to wander
    /// about. Each has its own tick for a step, so they do not all take
    /// one at once. A bot looks the way it walks.
    fn wander(&mut self, map: &Map, players: Players, monster: &mut Monster, i: usize) {
        // A hound has no home: what it keeps there is no tile.
        let Some(home) = monster.home.filter(|_| monster.kind != Kind::Hound) else {
            return;
        };
        if !(self.ticks + i as u32).is_multiple_of(monster.kind.wanders().0) {
            return;
        }
        let to = self.roam(map, players, *monster, home);
        if monster.kind == Kind::Bot && to != (monster.x, monster.y) {
            monster.facing = toward((monster.x, monster.y), to);
        }
        (monster.x, monster.y) = to;
    }

    /// The Pinchbat swoops at the tile it aimed at and takes a share of the
    /// coins of whoever still stands there, unless another thief has
    /// theirs. A Will-o'-wisp does the same, and an Armoured Imp throws its
    /// hook down the line it aimed along, at the first hero in the way.
    fn pinch(
        &mut self,
        run: &Run,
        map: &Map,
        players: Players,
        thief: &mut Monster,
        direction: Direction,
    ) {
        let hooked = ray(map, (thief.x, thief.y), direction, thief.kind.reach())
            .find_map(|(x, y)| self.player_at(players, x, y));
        let Some(victim) = hooked.filter(|p| !self.is_guarded(p.seat)) else {
            return;
        };
        let loot = run.carried(victim, self) * PINCH_PERCENT / 100;
        let taken = &mut self.stolen[victim.seat as usize];
        if *taken == 0 && loot > 0 {
            *taken = loot;
            thief.robbed = Some(victim.seat);
        }
    }

    /// The Safeback comes down on every tile around it, corners too.
    fn slam(&mut self, players: Players, safeback: Monster) {
        for player in players {
            if beside((safeback.x, safeback.y), (player.x, player.y)) && !self.is_out(player) {
                self.wound(player.seat, SAFEBACK_HIT);
            }
        }
    }

    /// The Mintmaster's hammer comes down, and the floor throws everyone
    /// within its reach.
    fn stamp(&mut self, players: Players, mintmaster: Monster) {
        for player in players {
            let gap = mintmaster.x.abs_diff(player.x) + mintmaster.y.abs_diff(player.y);
            if gap <= MINTMASTER_REACH && !self.is_out(player) {
                self.wound(player.seat, MINTMASTER_HIT);
            }
        }
    }

    /// The Thornling's thorn flies along its aim, over monsters and chests,
    /// and hurts the first hero in its way, unless a wall is.
    fn spit(&mut self, map: &Map, players: Players, thornling: Monster, direction: Direction) {
        let hit = ray(map, (thornling.x, thornling.y), direction, THORNLING_REACH)
            .find_map(|(x, y)| self.player_at(players, x, y));
        if let Some(seat) = hit.map(|p| p.seat) {
            self.wound(seat, THORN_HIT);
        }
    }

    /// A Wyrmling's fire fills the line it aimed along, as far as it reaches
    /// or up to a wall, and hurts every hero in it. An arm of the Golem's
    /// cross and a line of the Dragon's fire do the same.
    fn burn(
        &mut self,
        map: &Map,
        players: Players,
        monster: Monster,
        direction: Direction,
        hit: u16,
    ) {
        for (x, y) in ray(map, (monster.x, monster.y), direction, monster.kind.reach()) {
            if let Some(seat) = self.player_at(players, x, y).map(|p| p.seat) {
                self.wound(seat, hit);
            }
        }
    }

    /// The Gold Golem's fists come down, and the floor breaks in a cross
    /// around it: every hero on one of its arms is hurt.
    fn pound(&mut self, map: &Map, players: Players, golem: Monster) {
        for direction in Direction::ALL {
            self.burn(map, players, golem, direction, GOLEM_HIT);
        }
    }

    /// The Dragon's fire hurts every hero in its three lines.
    fn firestorm(&mut self, map: &Map, players: Players, dragon: Monster, direction: Direction) {
        for (x, y) in blaze(map, dragon, direction) {
            if let Some(seat) = self.player_at(players, x, y).map(|p| p.seat) {
                self.wound(seat, DRAGON_HIT);
            }
        }
    }

    /// The free tile at a hero's side that is nearest to a monster.
    fn side_of(
        &self,
        map: &Map,
        players: Players,
        monster: Monster,
        (x, y): (u8, u8),
    ) -> Option<(u8, u8)> {
        let sides = Direction::ALL.into_iter().map(|side| side.from(x, y));
        sides
            .filter(|&(x, y)| self.is_free(map, players, monster.kind, x, y))
            .min_by_key(|&(x, y)| monster.x.abs_diff(x) + monster.y.abs_diff(y))
    }

    /// The Mintmaster strikes gold blanks that come alive: dead slimes of
    /// the pack wake on free floor two steps from him. The Alpha howls for
    /// his Werewolves the same way, and the Dragon's eggs hatch Wyrmlings.
    fn call_pack(&mut self, run: &Run, players: Players, master: Monster) {
        let map = Map::of(run);
        let kind = match master.kind {
            Kind::Alpha => Kind::Werewolf,
            Kind::Dragon => Kind::Wyrmling,
            _ => Kind::Slime,
        };
        let mut dead = (0..map.slimes()).filter(|&i| Kind::of(run.dungeon, map, i) == kind);
        let mut struck = 0;
        for direction in Direction::ALL {
            let (x, y) = direction.from(master.x, master.y);
            if map.is_wall(x, y) {
                continue;
            }
            let (x, y) = direction.from(x, y);
            if !self.is_free(map, players, kind, x, y) {
                continue;
            }
            let Some(i) = dead.find(|&i| self.list[i].health == 0) else {
                return;
            };
            self.list[i] = Monster::wakes(kind, (x, y), run.room);
            struck += 1;
            if struck == MASTER_BLANKS {
                return;
            }
        }
    }

    /// The imp takes its fee from a debtor on the tile in front of it:
    /// a share of what they carry. It hurts nobody and pays off nothing.
    fn levy(&mut self, run: &Run, players: Players, imp: Monster, direction: Direction) {
        let (x, y) = direction.from(imp.x, imp.y);
        let due = |p: &&Account<PlayerState>| self.owes(p) && !self.is_guarded(p.seat);
        if let Some(debtor) = self.player_at(players, x, y).filter(due) {
            let fee = run.carried(debtor, self) * run.room.collection_fee_percent() / 100;
            self.fees[debtor.seat as usize] += fee;
        }
    }

    /// Takes health off a hero, and notes the tick if that fells them.
    /// Nothing gets past a shield that is up, or catches a hero in a dash.
    fn wound(&mut self, seat: u8, hit: u16) {
        if self.is_guarded(seat) {
            return;
        }
        self.damage[seat as usize] += hit;
        if self.is_dead(seat) && !self.reprieve(seat) {
            self.fell_at[seat as usize] = self.ticks + 1;
        }
    }

    /// Burns up the writ of a hero who has just been felled, if they carry
    /// one, and leaves them a heart. Returns whether it did.
    fn reprieve(&mut self, seat: u8) -> bool {
        let seat = seat as usize;
        if std::mem::take(&mut self.writs[seat]) {
            self.damage[seat] = self.health[seat].saturating_sub(HEART);
            return true;
        }
        false
    }

    /// Hides a seat's hero from the monsters for a while.
    pub fn shade(&mut self, seat: u8) {
        self.shaded_until[seat as usize] = self.ticks + SHADE_TICKS;
    }

    /// Whoever strikes, throws or picks a lock steps out of the shade.
    pub fn unshade(&mut self, seat: u8) {
        self.shaded_until[seat as usize] = 0;
    }

    /// One step of a laden Pinchbat or a scared monster away from a hero:
    /// to the free tile beside it that is furthest from them, if that is
    /// any further than where it is. Returns the tile it ends on.
    fn flee(&self, map: &Map, players: Players, bat: Monster, from: (u8, u8)) -> (u8, u8) {
        let gap = |&(x, y): &(u8, u8)| x.abs_diff(from.0) + y.abs_diff(from.1);
        let here = (bat.x, bat.y);
        Direction::ALL
            .iter()
            .map(|direction| direction.from(bat.x, bat.y))
            .filter(|&(x, y)| self.is_free(map, players, bat.kind, x, y))
            .max_by_key(gap)
            .filter(|there| gap(there) > gap(&here))
            .unwrap_or(here)
    }

    /// One step of a slime that has nobody to go after. One a chase has led
    /// away goes back toward its home. Near it, the dice pick a direction,
    /// and the slime takes the step only if that keeps it near. A bot keeps
    /// to the way it is going for as long as that is open, as someone with
    /// somewhere to be does. Returns the tile it ends on.
    fn roam(&mut self, map: &Map, players: Players, slime: Monster, home: [u8; 2]) -> (u8, u8) {
        let (_, leash) = slime.kind.wanders();
        let from_home = |x: u8, y: u8| x.abs_diff(home[0]) + y.abs_diff(home[1]);
        if from_home(slime.x, slime.y) > leash {
            return self.approach(map, players, slime, (home[0], home[1]));
        }
        let ahead = slime.facing.from(slime.x, slime.y);
        let on = slime.kind == Kind::Bot
            && from_home(ahead.0, ahead.1) <= leash
            && self.is_free(map, players, slime.kind, ahead.0, ahead.1);
        if on {
            return ahead;
        }
        let (x, y) = Direction::ALL[self.dice.below(4) as usize].from(slime.x, slime.y);
        if from_home(x, y) <= leash && self.is_free(map, players, slime.kind, x, y) {
            (x, y)
        } else {
            (slime.x, slime.y)
        }
    }

    /// The closest player a monster can notice. The lower seat wins a tie.
    /// A thief with empty claws has no eyes for a hero who has been robbed
    /// already, and an imp none for one who owes nothing.
    fn nearest<'a>(&self, players: Players<'a, '_>, monster: Monster) -> Option<&'a PlayerState> {
        let hunts = monster.robbed.is_none();
        let mut nearest = None;
        let sight = monster.kind.sight();
        // Nobody is noticed from further off than a ring's wearer.
        let mut closest = sight + GLOW_TILES as u8 + 1;
        for player in players {
            // Most heroes are far off: they are passed over before anything
            // else is looked up.
            let gap = monster.x.abs_diff(player.x) + monster.y.abs_diff(player.y);
            if gap >= closest || gap > sight.saturating_add_signed(player.glow()) {
                continue;
            }
            let spared = match monster.kind {
                kind if kind.steals() => hunts && self.stolen[player.seat as usize] > 0,
                Kind::Imp => !self.owes(player),
                // An imp finds whoever owes; nothing else sees into the shade.
                _ => self.ticks < self.shaded_until[player.seat as usize],
            };
            if !spared && !self.is_out(player) {
                nearest = Some(&**player);
                closest = gap;
            }
        }
        nearest
    }

    /// Whether another bot is nearer to a hero than this one. Only the
    /// nearest goes for them, so that a room of bots does not fall on one
    /// hero together. Of two as near, the one further up and left goes.
    fn has_a_nearer_bot(&self, hero: &PlayerState, bot: Monster) -> bool {
        let gap = |x: u8, y: u8| x.abs_diff(hero.x) + y.abs_diff(hero.y);
        let mine = (gap(bot.x, bot.y), bot.y, bot.x);
        let bots = &self.list[IMPS..IMPS + MAX_SEATS];
        bots.iter().any(|other| {
            other.kind == Kind::Bot
                && other.health > 0
                && (gap(other.x, other.y), other.y, other.x) < mine
        })
    }

    /// A bot strikes the tile in front of it, as a hero with a sword does,
    /// and stays where it stands.
    fn cut(&mut self, players: Players, bot: Monster, direction: Direction) {
        let (x, y) = direction.from(bot.x, bot.y);
        if let Some(seat) = self.player_at(players, x, y).map(|p| p.seat) {
            self.wound(seat, BOT_HIT);
            if !self.is_guarded(seat) {
                self.reel(seat);
            }
        }
    }

    /// The slime leaps along its aim and hurts the first player in its way.
    /// A Werewolf, the Alpha and a hound charge the same way, further and
    /// harder.
    /// Whoever has stepped aside is missed. Returns the tile it lands on,
    /// which is never one by the gate: it stops short of those.
    fn pounce(
        &mut self,
        map: &Map,
        players: Players,
        slime: Monster,
        direction: Direction,
    ) -> (u8, u8) {
        let (mut at, mut lands) = ((slime.x, slime.y), (slime.x, slime.y));
        let (reach, hit) = slime.kind.leap();
        for _ in 0..reach {
            let (x, y) = direction.from(at.0, at.1);
            if let Some(seat) = self.player_at(players, x, y).map(|p| p.seat) {
                self.wound(seat, hit);
                break;
            }
            if self.is_solid(map, x, y) || self.at(x, y).is_some() {
                break;
            }
            at = (x, y);
            if lands == direction.opposite().from(x, y) && !map.by_gate(x, y) {
                lands = at;
            }
        }
        lands
    }

    /// One step toward a tile: along the longer way first, and to the side
    /// when the way straight ahead is blocked. There is no path search, which
    /// keeps a tick cheap. Returns the tile the slime ends on.
    fn approach(&self, map: &Map, players: Players, slime: Monster, to: (u8, u8)) -> (u8, u8) {
        ways((slime.x, slime.y), to)
            .iter()
            .map(|direction| direction.from(slime.x, slime.y))
            .find(|&(x, y)| self.is_free(map, players, slime.kind, x, y))
            .unwrap_or((slime.x, slime.y))
    }

    /// A hound's step toward its prey, and the way it went. Where the way
    /// is open it goes as the others do. Where it is not it keeps on along
    /// the wall, and turns back on its last step only when nothing else is
    /// open: without that it would step to and fro at the first corner
    /// between it and a hero until the run is over.
    fn hunt(
        &self,
        map: &Map,
        players: Players,
        hound: Monster,
        to: (u8, u8),
    ) -> ((u8, u8), Direction) {
        let from = (hound.x, hound.y);
        let back = hound.facing.opposite();
        ways(from, to)
            .iter()
            .chain(&[hound.facing])
            .chain(&Direction::ALL)
            .filter(|&&way| way != back)
            .chain(&[back])
            .map(|&way| (way.from(from.0, from.1), way))
            .find(|&((x, y), _)| self.is_free(map, players, hound.kind, x, y))
            .unwrap_or((from, hound.facing))
    }

    /// Coins thrown in the Usurer's way by the hero he is after. He stops
    /// to pick them up, a few times in one chase.
    pub fn hold_off(&mut self, seat: u8) -> Result<()> {
        let usurer = &mut self.usurer;
        require!(usurer.prey == Some(seat), PawnError::NotHunted);
        require!(usurer.throws < MAX_THROWS, PawnError::NoMoreThrows);
        usurer.throws += 1;
        usurer.wait += THROW_HOLD_TICKS;
        Ok(())
    }

    /// One hero's blow on another, struck when `tick` ticks were due.
    /// Returns whether it felled them.
    pub fn strike(&mut self, victim: u8, by: u8, hit: u16, tick: u32) -> bool {
        let seat = victim as usize;
        self.damage[seat] += hit;
        self.reel(victim);
        if !self.is_dead(victim) || self.reprieve(victim) {
            return false;
        }
        // By the clock, not by the ticks played: a room that lets its
        // monsters fall behind does not get to date a death back. Never
        // zero, which would mean they are still standing.
        self.fell_at[seat] = tick.max(1);
        self.slain_by[seat] = Some(by);
        true
    }

    /// A player's hit on monster `i`. A monster that lives is thrown back as
    /// far as there is room, and loses its wind-up. A Safeback's shell takes
    /// any blow from the front, and one that gets past it neither moves it
    /// nor stops its slam. Nothing moves the Mintmaster or stops his hammer
    /// either. A Pinchbat that dies gives back what it took, if the hero it
    /// took it from is still in the dungeon. A hound of the last wave is
    /// thrown back like any other and takes no harm from it.
    pub fn hit(
        &mut self,
        run: &Run,
        players: Players,
        i: usize,
        swing: Swing,
        dice: &mut Dice,
    ) -> Blow {
        let map = Map::of(run);
        let mut monster = self.list[i];
        let kind = monster.kind;
        if kind == Kind::Safeback && swing.direction == monster.facing.opposite() {
            return Blow {
                killed: false,
                pays: false,
                fragment: None,
                knocked: 0,
            };
        }
        let before = monster.health;
        let harmed = kind != Kind::Hound || self.hounds < HOUND_WAVES;
        monster.health = before.saturating_sub(if harmed { swing.power } else { 0 });
        let killed = monster.health == 0;
        if killed {
            monster.aim = None;
            monster.wait = RESPAWN_TICKS;
            if let Some(seat) = monster.robbed.take() {
                let robbed = players.iter().find(|p| p.seat == seat);
                if robbed.is_some_and(|p| !self.is_out(p)) {
                    self.stolen[seat as usize] = 0;
                }
            }
        } else if kind != Kind::Safeback && !kind.is_master() {
            // A blow stops what a monster was about to do and knocks it a
            // tile back. A bot takes it as a hero does: it holds its ground
            // and strikes all the same. Only what throws a monster further
            // moves it, the mallet and the shield.
            let stands = kind == Kind::Bot;
            if !stands {
                monster.aim = None;
                monster.wait = monster.wait.max(SLIME_WINDUP_TICKS);
            }
            let push = if stands && swing.push == 1 {
                0
            } else {
                swing.push
            };
            for _ in 0..push {
                let (x, y) = swing.direction.from(monster.x, monster.y);
                if !self.is_free(map, players, kind, x, y) {
                    break;
                }
                (monster.x, monster.y) = (x, y);
            }
        }
        self.list[i] = monster;
        // A Hoarder spills one whenever a third of its health is gone, and
        // so does the dungeon's master, who calls for help then as well.
        let full = kind.health(run.room);
        let thirds = |health: u8| (full - health) / (full / 3);
        // An imp and a hound are the Usurer's own, and leave nothing.
        let pays = killed && kind != Kind::Imp && kind != Kind::Hound;
        let spills = match kind {
            _ if kind.is_boss() => thirds(monster.health) > thirds(before),
            _ => pays && dice.below(FRAGMENT_ONE_IN) == 0,
        };
        let knocked = match kind.is_master() {
            true => before - monster.health,
            false => 0,
        };
        if knocked > 0 && spills && !killed {
            self.call_pack(run, players, monster);
        }
        let fragment = spills.then(|| Potion::ALL[dice.below(3) as usize]);
        Blow {
            killed,
            pays,
            fragment,
            knocked,
        }
    }

    /// Drags monster `i` a tile against `direction`, towards whoever cracked
    /// the lash at it, if it lives and there is room. What a blow does not
    /// move, the lash does not either.
    pub fn pull(&mut self, run: &Run, players: Players, i: usize, direction: Direction) {
        let monster = self.list[i];
        let kind = monster.kind;
        if monster.health == 0 || kind == Kind::Safeback || kind == Kind::Bot || kind.is_master() {
            return;
        }
        let (x, y) = direction.opposite().from(monster.x, monster.y);
        if self.is_free(&Map::of(run), players, kind, x, y) {
            (self.list[i].x, self.list[i].y) = (x, y);
        }
    }

    /// The Merchant's price for a good at `tick`, in hundredths of a
    /// percent of par.
    pub fn price(&self, good: Good, tick: u32) -> u64 {
        self.markets[good as usize].price(tick)
    }

    /// What a crack of the lash knocks loose from monster `i`, out of what
    /// the run's monsters have still to give.
    pub fn shake_loose(&mut self, hero: &mut PlayerState, i: usize) {
        let loot = LASH_DUST.min(self.loot_left);
        self.loot_left -= loot;
        hero.loot[self.list[i].kind.good() as usize] += loot;
    }

    /// What the kill of monster `i` leaves its killer, in the good of its
    /// kind and by what they have borrowed: their share of what the run's
    /// monsters have still to give. The first kill of a run pays
    /// `Run::slime_drop` in full, and every one after it a little less.
    /// A Ring of Greed takes more of it, and so does a kill of the good
    /// this run is after. Both leave less for later.
    pub fn leave_loot(&mut self, run: &Run, killer: &mut PlayerState, i: usize) {
        let good = self.list[i].kind.good();
        let share = run.slime_drop(killer.borrowed) * self.loot_left / run.loot_budget();
        let greed = if killer.wears(Gear::Ring) {
            RING_PERCENT
        } else {
            0
        };
        let wanted = if good == run.wanted() {
            TILT_PERCENT
        } else {
            0
        };
        let loot = (share * (100 + greed + wanted) / 100).min(self.loot_left);
        self.loot_left -= loot;
        killer.loot[good as usize] += loot;
    }

    /// How much faster than at the start the dead come back, in percent:
    /// faster the more the heroes still inside owe, and twice as fast once
    /// the gate is open.
    pub fn stir(&self, run: &Run, players: Players) -> u64 {
        let owed: u64 = players
            .iter()
            .filter(|p| !self.is_out(p))
            .map(|p| p.borrowed)
            .sum();
        let most = players.len() as u64 * run.loan_limit();
        let patience = if self.ticks >= run.gate_tick() {
            100
        } else {
            0
        };
        owed * DEBT_STIR_PERCENT / most + patience
    }

    /// Wakes what is due at this tick: dead slimes whose rest is over, the
    /// extra ones of the surge once the gate is open, an imp for whoever
    /// still owes then, now and then the Hoarder, and the hounds once time
    /// is up.
    fn wake(&mut self, run: &Run, map: &Map, players: Players) {
        let open = self.ticks >= run.gate_tick();
        let pack = match open {
            true => (map.slimes() * (100 + SURGE_PERCENT) / 100).min(MASTER),
            false => map.slimes(),
        };
        // A tick takes one off the rest of the dead, and the stir takes its
        // share on top, spread evenly over the ticks.
        let stir = self.stir(run, players);
        let ticks = self.ticks as u64;
        let rest = 1 + (ticks + 1) * stir / 100 - ticks * stir / 100;

        // Worked out only if something wakes, which is rare.
        let mut lairs: Option<Vec<(u8, u8)>> = None;
        for i in 0..pack {
            let slime = &mut self.list[i];
            if slime.health > 0 {
                continue;
            }
            slime.wait = slime.wait.saturating_sub(rest as u8);
            if slime.wait == 0 {
                let free = lairs.get_or_insert_with(|| self.free_lairs(map, players));
                self.rouse(i, Kind::of(run.dungeon, map, i), run.room, free, |_| true);
            }
        }

        // The dungeon's master wakes once, where the map has him lie: the
        // Mintmaster in front of his press. The dice set the tick as the
        // gate opens, when nobody can borrow any more to make his dust
        // worth more. Until he gets up he lies there asleep, and nothing
        // else can stand on his tile.
        let gate = run.gate_tick();
        if self.ticks == gate {
            let open_for = (run.room.run_slots() / TICK_SLOTS) as u32 - gate;
            let within = (open_for * MASTER_WITHIN_PERCENT / 100) as u64;
            let wait = MASTER_QUIET_TICKS + MASTER_WARNING_TICKS + self.dice.below(within) as u32;
            self.master_at = gate + wait;
        }
        if self.master_at != 0 && self.ticks >= self.master_at {
            let master = Kind::master(run.dungeon);
            self.list[MASTER] = Monster::wakes(master, map.press(), run.room);
            self.master_at = 0;
        }

        // A little after the gate has opened the Usurer has an imp after
        // each hero who owes him. It comes out of the nearest lair they
        // cannot see, and when it dies another is sent as soon as a slime
        // would be back.
        // It is gone the moment its hero is out or the debt is settled.
        let sent = self.ticks >= gate + IMP_AFTER_GATE_TICKS;
        for player in players {
            let i = IMPS + player.seat as usize;
            if !sent || !self.owes(player) || self.is_out(player) {
                self.list[i].health = 0;
                continue;
            }
            if self.list[i].health > 0 {
                continue;
            }
            self.list[i].wait = self.list[i].wait.saturating_sub(rest as u8);
            if self.list[i].wait > 0 {
                continue;
            }
            let free = lairs.get_or_insert_with(|| self.free_lairs(map, players));
            let gap = |&at: &usize| free[at].0.abs_diff(player.x) + free[at].1.abs_diff(player.y);
            if let Some(nearest) = (0..free.len()).min_by_key(gap) {
                self.list[i] = Monster::wakes(Kind::Imp, free.swap_remove(nearest), run.room);
            }
        }

        let due = self.ticks > 0 && self.ticks.is_multiple_of(HOARDER_TICKS);
        if due && !open && self.list[HOARDER].health == 0 {
            let free = lairs.get_or_insert_with(|| self.free_lairs(map, players));
            let seats = run.room.seats();
            self.rouse(HOARDER, Kind::Hoarder, run.room, free, |(x, y)| {
                (0..seats).all(|seat| {
                    let (sx, sy) = map.spawn(seat);
                    x.abs_diff(sx) + y.abs_diff(sy) >= HOARDER_DISTANCE
                })
            });
        }

        // Time is up: the Usurer looses his hounds, a wave at a time. Each
        // fills the places of the hounds that have fallen, and the ones
        // still up run on with it. They come for the heroes in turn, each
        // out of the nearest lair its hero cannot see, as an imp does.
        let waves = HOUND_WAVES as u32;
        let overtime = (run.room.overtime_slots() / TICK_SLOTS) as u32;
        let next = run.time_up_tick() + self.hounds as u32 * overtime / waves;
        if self.hounds < HOUND_WAVES && self.ticks >= next {
            self.hounds += 1;
            let inside: Vec<_> = players.iter().filter(|p| !self.is_out(p)).collect();
            let pack = match inside.len() {
                0 => 0,
                heroes => (HOUND_PACK + HOUNDS_A_HERO * heroes).min(MAX_HOUNDS as usize),
            };
            let free = lairs.get_or_insert_with(|| self.free_lairs(map, players));
            for (hound, i) in (HOUNDS..HOUNDS + pack).enumerate() {
                if self.list[i].health > 0 {
                    continue;
                }
                let hero = inside[hound % inside.len()];
                let gap = |&at: &usize| free[at].0.abs_diff(hero.x) + free[at].1.abs_diff(hero.y);
                if let Some(nearest) = (0..free.len()).min_by_key(gap) {
                    self.list[i] = Monster::wakes(Kind::Hound, free.swap_remove(nearest), run.room);
                }
            }
        }
    }

    /// The lairs something may wake in now: empty, with no hero near enough
    /// to see it happen, and away from the gate.
    fn free_lairs(&self, map: &Map, players: Players) -> Vec<(u8, u8)> {
        let far = |x: u8, y: u8| {
            players
                .iter()
                .all(|p| self.is_out(p) || x.abs_diff(p.x) + y.abs_diff(p.y) >= WAKE_DISTANCE)
        };
        let lairs = map.lairs().iter().copied();
        lairs
            .filter(|&(x, y)| {
                map.from_gate(x, y) >= WAKE_DISTANCE && self.at(x, y).is_none() && far(x, y)
            })
            .collect()
    }

    /// Wakes a monster in one of the free lairs that will do. If none will,
    /// it stays down and tries again at the next tick.
    fn rouse(
        &mut self,
        i: usize,
        kind: Kind,
        room: RoomSize,
        free: &mut Vec<(u8, u8)>,
        will_do: impl Fn((u8, u8)) -> bool,
    ) {
        let fitting: Vec<usize> = (0..free.len()).filter(|&at| will_do(free[at])).collect();
        if fitting.is_empty() {
            return;
        }
        let (x, y) = free.swap_remove(fitting[self.dice.below(fitting.len() as u64) as usize]);
        self.list[i] = Monster::wakes(kind, (x, y), room);
    }
}

/// Whether two tiles touch, at a side or at a corner.
fn beside(a: (u8, u8), b: (u8, u8)) -> bool {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) == 1
}

/// The ways to try for a step from one tile toward another, the best first.
fn ways(from: (u8, u8), to: (u8, u8)) -> &'static [Direction] {
    use Direction::*;
    let (dx, dy) = (from.0.abs_diff(to.0), from.1.abs_diff(to.1));
    match (dx >= dy, dx.min(dy) > 0, to.0 > from.0, to.1 > from.1) {
        (true, true, true, true) => &[Right, Down],
        (true, true, true, false) => &[Right, Up],
        (true, true, false, true) => &[Left, Down],
        (true, true, false, false) => &[Left, Up],
        (false, true, true, true) => &[Down, Right],
        (false, true, true, false) => &[Up, Right],
        (false, true, false, true) => &[Down, Left],
        (false, true, false, false) => &[Up, Left],
        (true, false, true, _) => &[Right, Up, Down],
        (true, false, false, _) => &[Left, Up, Down],
        (false, false, _, true) => &[Down, Right, Left],
        (false, false, _, false) => &[Up, Right, Left],
    }
}

/// The way from one tile to another, along the longer side.
fn toward(from: (u8, u8), to: (u8, u8)) -> Direction {
    match from.0.abs_diff(to.0) >= from.1.abs_diff(to.1) {
        true if to.0 > from.0 => Direction::Right,
        true => Direction::Left,
        false if to.1 > from.1 => Direction::Down,
        false => Direction::Up,
    }
}

/// The tiles down a line from one, as far as it reaches or a wall stops it.
fn ray(
    map: &Map,
    from: (u8, u8),
    direction: Direction,
    reach: u8,
) -> impl Iterator<Item = (u8, u8)> + '_ {
    let mut at = from;
    (0..reach).map_while(move |_| {
        at = direction.from(at.0, at.1);
        (!map.is_wall(at.0, at.1)).then_some(at)
    })
}

/// The tiles the Dragon's fire fills when he breathes one way: the line
/// from the middle of him and the one at either side of it. A wall stops
/// each line on its own.
fn blaze(map: &Map, dragon: Monster, direction: Direction) -> impl Iterator<Item = (u8, u8)> + '_ {
    let middle = (dragon.x, dragon.y);
    let sides = direction.sides().map(|side| side.from(middle.0, middle.1));
    [middle, sides[0], sides[1]]
        .into_iter()
        .filter(|&(x, y)| !map.is_wall(x, y))
        .flat_map(move |from| ray(map, from, direction, DRAGON_REACH))
}

/// The direction in which a monster would strike at a player on `prey`, if
/// it can from where it stands. A slime pounces in a straight line, as far
/// as it reaches and with no wall between, and so does a wolf's charge, a
/// Thornling's thorn, a Wyrmling's fire, an Armoured Imp's hook, an arm of
/// the Gold Golem's cross and the middle of the Dragon's fire. A Pinchbat
/// swoops at the tile next to it, a wisp reaches for the purse there, and
/// an imp takes its fee there. A Safeback slams whoever is beside it, at a
/// corner too, and the Mintmaster's hammer reaches whoever is a few steps
/// from him.
fn aim(map: &Map, monster: Monster, prey: (u8, u8)) -> Option<Direction> {
    let from = (monster.x, monster.y);
    let reach = match monster.kind {
        Kind::Dragon => {
            let burns = |&way: &Direction| blaze(map, monster, way).any(|at| at == prey);
            return Direction::ALL.into_iter().find(burns);
        }
        Kind::Slime | Kind::Hoarder | Kind::Werewolf | Kind::Alpha | Kind::Hound => {
            monster.kind.leap().0
        }
        Kind::Bot => 1,
        Kind::Safeback => return beside(from, prey).then(|| toward(from, prey)),
        Kind::Mintmaster => {
            let gap = from.0.abs_diff(prey.0) + from.1.abs_diff(prey.1);
            return (gap <= MINTMASTER_REACH).then(|| toward(from, prey));
        }
        kind => kind.reach(),
    };
    let direction = match (prey.0.cmp(&from.0), prey.1.cmp(&from.1)) {
        (Equal, Less) => Direction::Up,
        (Greater, Equal) => Direction::Right,
        (Equal, Greater) => Direction::Down,
        (Less, Equal) => Direction::Left,
        _ => return None,
    };
    ray(map, from, direction, reach)
        .any(|at| at == prey)
        .then_some(direction)
}
