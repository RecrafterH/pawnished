//! The monsters of a run and what they do to its players: Gilded Slimes,
//! which wander about their lairs, hop after the nearest player and pounce,
//! and wake again after they die, the Hoarder, a fat one that shows up once
//! a minute, and the Usurer, who comes for whoever's debt has crossed the
//! red line.

use std::cmp::Ordering::{Equal, Greater, Less};

use anchor_lang::prelude::*;

use crate::{
    constants::*,
    dice::Dice,
    error::PawnError,
    map::Map,
    market::Market,
    state::{Direction, PlayerState, Potion, Run},
};

#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace,
)]
pub enum Kind {
    #[default]
    Slime,
    Hoarder,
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
    /// The fragment it left behind, by what its colour brews.
    pub fragment: Option<Potion>,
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
    /// None for one that stays where it is, as the Hoarder does.
    pub home: Option<[u8; 2]>,
}

/// The Usurer out collecting. He goes straight for his prey, through walls
/// and slimes alike.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Collector {
    pub x: u8,
    pub y: u8,
    /// The seat he is after. None while everyone is on the right side of the line.
    pub prey: Option<u8>,
    /// Ticks until he takes his next step.
    pub wait: u8,
    /// How often his prey has thrown coins in his way in this chase.
    pub throws: u8,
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
    /// The hit ledger: damage each seat has taken, in tenths of a heart. It
    /// lives here because a tick may not write to a player's own account.
    pub damage: [u16; MAX_SEATS],
    /// The damage each seat's hero can take, set as the room goes down.
    pub health: [u16; MAX_SEATS],
    /// How many ticks had been played when each seat's hero fell. Zero for
    /// the living: nothing attacks in the first ticks.
    pub fell_at: [u32; MAX_SEATS],
    pub usurer: Collector,
    /// The seats he has caught. They keep nothing.
    pub seized: [bool; MAX_SEATS],
    /// For each seat whose hero fell to another hero, the seat that struck
    /// them down.
    pub slain_by: [Option<u8>; MAX_SEATS],
    /// The Merchant's price for dust lives here too: see `Market`.
    pub market: Market,
    /// The dust the monsters of this run have still to leave, at par.
    pub dust_left: u64,
    /// Picks where the dead wake, and goes into what a kill leaves. The
    /// oracle starts it afresh with every mark of the tide.
    pub dice: Dice,
    pub bump: u8,
}

/// A run's players in seat order, as `PlayerState::load_all` returns them.
type Players<'a, 'info> = &'a [Account<'info, PlayerState>];

impl Monsters {
    /// Wakes the slimes of the map, each in a lair of its own that the dice
    /// pick.
    pub fn place(&mut self, map: &Map, dice: &mut Dice) {
        let mut lairs = map.lairs().to_vec();
        for monster in &mut self.list[..map.slimes()] {
            let (x, y) = lairs.swap_remove(dice.below(lairs.len() as u64) as usize);
            *monster = Monster {
                x,
                y,
                health: SLIME_HEALTH,
                home: Some([x, y]),
                ..Default::default()
            };
        }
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

    fn is_free(&self, map: &Map, players: Players, x: u8, y: u8) -> bool {
        !map.is_wall(x, y) && self.at(x, y).is_none() && self.player_at(players, x, y).is_none()
    }

    /// Plays the ticks that are due. Calling this late or twice does no harm.
    pub fn catch_up(&mut self, run: &Run, players: Players, due: u32) {
        let map = Map::of(run.room);
        let until = due.min(self.ticks + MAX_TICKS_PER_CALL);
        while self.ticks < until {
            self.wake(run, map, players);
            if self.ticks >= CALM_TICKS {
                for i in 0..MAX_MONSTERS {
                    self.act(run, map, players, i);
                }
            }
            self.collect(run, map, players);
            self.ticks += 1;
        }
    }

    /// The Usurer's turn. He stays on his prey for as long as their debt is
    /// over the line, and gives up the moment they pay at the gate or win
    /// enough to get back under it. With nobody over the line he is not out
    /// at all.
    fn collect(&mut self, run: &Run, map: &Map, players: Players) {
        let slot = run.slot_of_tick(self.ticks + 1);
        let owes = |p: &PlayerState| !self.is_out(p) && run.is_over_the_line(p, slot);
        let mut usurer = self.usurer;
        let still_owes = |p: &&Account<PlayerState>| Some(p.seat) == usurer.prey && owes(p);
        let Some(prey) = players.iter().find(still_owes) else {
            // Someone new, the lowest seat first. He starts from the stall
            // nearest to them and gloats before he sets off.
            usurer.prey = None;
            if let Some(prey) = players.iter().find(|p| owes(p)) {
                let gap = |&&(x, y): &&(u8, u8)| x.abs_diff(prey.x) + y.abs_diff(prey.y);
                if let Some(&(x, y)) = map.stalls().iter().min_by_key(gap) {
                    usurer = Collector {
                        x,
                        y,
                        prey: Some(prey.seat),
                        wait: USURER_WARNING_TICKS,
                        throws: 0,
                    };
                }
            }
            self.usurer = usurer;
            return;
        };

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
                self.seized[seat] = true;
                usurer.prey = None;
            }
        }
        self.usurer = usurer;
    }

    /// One slime's turn. It pounces when its wind-up is over; otherwise it
    /// starts one if a player is in reach, or hops closer. After a pounce it
    /// can wind up again on its next turn. With nobody in sight it wanders.
    fn act(&mut self, run: &Run, map: &Map, players: Players, i: usize) {
        let mut slime = self.list[i];
        if slime.health == 0 {
            return;
        }
        slime.wait = slime.wait.saturating_sub(1);
        let ready = slime.wait == 0;

        if let Some(direction) = slime.aim {
            if ready {
                (slime.x, slime.y) = self.pounce(map, players, slime, direction);
                slime.aim = None;
                slime.wait = SLIME_REST_TICKS;
            }
        } else if let Some(prey) = self.nearest(players, slime) {
            match aim(map, slime, prey) {
                Some(direction) if ready => {
                    slime.aim = Some(direction);
                    slime.wait = run.room.windup_ticks();
                }
                // Hopping is slower than the clock: only every other tick.
                None if self.ticks.is_multiple_of(SLIME_STEP_TICKS) => {
                    (slime.x, slime.y) = self.approach(map, players, slime, (prey.x, prey.y))
                }
                _ => {}
            }
        } else if let Some(home) = slime.home {
            // Each has its own tick for it, so they do not all step at once.
            if (self.ticks + i as u32).is_multiple_of(ROAM_TICKS) {
                (slime.x, slime.y) = self.roam(map, players, slime, home);
            }
        }
        self.list[i] = slime;
    }

    /// One step of a slime that has nobody to go after. One a chase has led
    /// away goes back toward its home. Near it, the dice pick a direction,
    /// and the slime takes the step only if that keeps it near. Returns the
    /// tile it ends on.
    fn roam(&mut self, map: &Map, players: Players, slime: Monster, home: [u8; 2]) -> (u8, u8) {
        let from_home = |x: u8, y: u8| x.abs_diff(home[0]) + y.abs_diff(home[1]);
        if from_home(slime.x, slime.y) > ROAM_LEASH {
            return self.approach(map, players, slime, (home[0], home[1]));
        }
        let (x, y) = Direction::ALL[self.dice.below(4) as usize].from(slime.x, slime.y);
        if from_home(x, y) <= ROAM_LEASH && self.is_free(map, players, x, y) {
            (x, y)
        } else {
            (slime.x, slime.y)
        }
    }

    /// The closest player a slime can notice. The lower seat wins a tie.
    fn nearest<'a>(&self, players: Players<'a, '_>, slime: Monster) -> Option<&'a PlayerState> {
        let mut nearest = None;
        let mut closest = SLIME_SIGHT + 1;
        for player in players {
            let gap = slime.x.abs_diff(player.x) + slime.y.abs_diff(player.y);
            if gap < closest && !self.is_out(player) {
                nearest = Some(&**player);
                closest = gap;
            }
        }
        nearest
    }

    /// The slime leaps along its aim and hurts the first player in its way.
    /// Whoever has stepped aside is missed. Returns the tile it lands on.
    fn pounce(
        &mut self,
        map: &Map,
        players: Players,
        slime: Monster,
        direction: Direction,
    ) -> (u8, u8) {
        let mut at = (slime.x, slime.y);
        for _ in 0..SLIME_REACH {
            let (x, y) = direction.from(at.0, at.1);
            if let Some(seat) = self.player_at(players, x, y).map(|p| p.seat) {
                self.damage[seat as usize] += SLIME_HIT;
                if self.is_dead(seat) {
                    self.fell_at[seat as usize] = self.ticks + 1;
                }
                break;
            }
            if map.is_wall(x, y) || self.at(x, y).is_some() {
                break;
            }
            at = (x, y);
        }
        at
    }

    /// One step toward a tile: along the longer way first, and to the side
    /// when the way straight ahead is blocked. There is no path search, which
    /// keeps a tick cheap. Returns the tile the slime ends on.
    fn approach(&self, map: &Map, players: Players, slime: Monster, to: (u8, u8)) -> (u8, u8) {
        use Direction::*;
        let across = if to.0 > slime.x { Right } else { Left };
        let along = if to.1 > slime.y { Down } else { Up };
        let (dx, dy) = (slime.x.abs_diff(to.0), slime.y.abs_diff(to.1));
        let tries: &[Direction] = match (dx >= dy, dx.min(dy) > 0) {
            (true, true) => &[across, along],
            (false, true) => &[along, across],
            (true, false) => &[across, Up, Down],
            (false, false) => &[along, Right, Left],
        };
        tries
            .iter()
            .map(|direction| direction.from(slime.x, slime.y))
            .find(|&(x, y)| self.is_free(map, players, x, y))
            .unwrap_or((slime.x, slime.y))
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
        if !self.is_dead(victim) {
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
    /// far as there is room, and loses its wind-up.
    pub fn hit(
        &mut self,
        map: &Map,
        players: Players,
        i: usize,
        swing: Swing,
        dice: &mut Dice,
    ) -> Blow {
        let mut slime = self.list[i];
        let before = slime.health;
        slime.health = before.saturating_sub(swing.power);
        let killed = slime.health == 0;
        slime.aim = None;
        if killed {
            slime.wait = RESPAWN_TICKS;
        } else {
            slime.wait = slime.wait.max(SLIME_WINDUP_TICKS);
            for _ in 0..swing.push {
                let (x, y) = swing.direction.from(slime.x, slime.y);
                if !self.is_free(map, players, x, y) {
                    break;
                }
                (slime.x, slime.y) = (x, y);
            }
        }
        self.list[i] = slime;
        // A Hoarder spills one whenever a third of its health is gone.
        let thirds = |health: u8| (HOARDER_HEALTH - health) / (HOARDER_HEALTH / 3);
        let spills = match slime.kind {
            Kind::Slime => killed && dice.below(FRAGMENT_ONE_IN) == 0,
            Kind::Hoarder => thirds(slime.health) > thirds(before),
        };
        let fragment = spills.then(|| Potion::ALL[dice.below(3) as usize]);
        Blow { killed, fragment }
    }

    /// The dust a kill leaves a player who has borrowed this much: their
    /// share of what the run's monsters have still to give. The first kill
    /// of a run pays `Run::slime_drop` in full, and every one after it a
    /// little less.
    pub fn leave_dust(&mut self, run: &Run, borrowed: u64) -> u64 {
        let dust = run.slime_drop(borrowed) * self.dust_left / run.dust_budget();
        self.dust_left -= dust;
        dust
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
    /// extra ones of the surge once the gate is open, and now and then the
    /// Hoarder, who has the last place in the list to himself.
    fn wake(&mut self, run: &Run, map: &Map, players: Players) {
        let open = self.ticks >= run.gate_tick();
        let pack = match open {
            true => (map.slimes() * (100 + SURGE_PERCENT) / 100).min(MAX_MONSTERS - 1),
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
                self.rouse(i, Kind::Slime, free, |_| true);
            }
        }

        let his = MAX_MONSTERS - 1;
        let due = self.ticks > 0 && self.ticks.is_multiple_of(HOARDER_TICKS);
        if due && !open && self.list[his].health == 0 {
            let free = lairs.get_or_insert_with(|| self.free_lairs(map, players));
            let seats = run.room.seats();
            self.rouse(his, Kind::Hoarder, free, |(x, y)| {
                (0..seats).all(|seat| {
                    let (sx, sy) = map.spawn(seat);
                    x.abs_diff(sx) + y.abs_diff(sy) >= HOARDER_DISTANCE
                })
            });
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
        free: &mut Vec<(u8, u8)>,
        will_do: impl Fn((u8, u8)) -> bool,
    ) {
        let fitting: Vec<usize> = (0..free.len()).filter(|&at| will_do(free[at])).collect();
        if fitting.is_empty() {
            return;
        }
        let (x, y) = free.swap_remove(fitting[self.dice.below(fitting.len() as u64) as usize]);
        self.list[i] = Monster {
            kind,
            x,
            y,
            home: (kind == Kind::Slime).then_some([x, y]),
            health: match kind {
                Kind::Slime => SLIME_HEALTH,
                Kind::Hoarder => HOARDER_HEALTH,
            },
            ..Default::default()
        };
    }
}

/// The direction in which a pounce would reach a player: they must be in a
/// straight line, close enough and with no wall between.
fn aim(map: &Map, slime: Monster, prey: &PlayerState) -> Option<Direction> {
    let direction = match (prey.x.cmp(&slime.x), prey.y.cmp(&slime.y)) {
        (Equal, Less) => Direction::Up,
        (Greater, Equal) => Direction::Right,
        (Equal, Greater) => Direction::Down,
        (Less, Equal) => Direction::Left,
        _ => return None,
    };
    let mut at = (slime.x, slime.y);
    for _ in 0..SLIME_REACH {
        at = direction.from(at.0, at.1);
        if at == (prey.x, prey.y) {
            return Some(direction);
        }
        if map.is_wall(at.0, at.1) {
            break;
        }
    }
    None
}
