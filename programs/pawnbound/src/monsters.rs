//! The monsters of a run and what they do to its players: Gilded Slimes,
//! which hop after the nearest player and pounce, and the Usurer, who comes
//! for whoever's debt has crossed the red line.

use std::cmp::Ordering::{Equal, Greater, Less};

use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::PawnError,
    map::Map,
    market::Market,
    state::{Direction, PlayerState, Run},
};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Monster {
    pub x: u8,
    pub y: u8,
    /// Hits it can still take. Zero means dead, or a slot never used.
    pub health: u8,
    /// Ticks until its wind-up is over, or until it has rested after a
    /// pounce or shaken off a hit.
    pub wait: u8,
    /// Set while it winds up: the direction it will pounce in.
    pub aim: Option<Direction>,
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
    pub bump: u8,
}

/// A run's players in seat order, as `PlayerState::load_all` returns them.
type Players<'a, 'info> = &'a [Account<'info, PlayerState>];

impl Monsters {
    /// Puts a slime on every slime spawn of the map.
    pub fn place(&mut self, map: &Map) {
        for (monster, &(x, y)) in self.list.iter_mut().zip(map.slimes()) {
            *monster = Monster {
                x,
                y,
                health: SLIME_HEALTH,
                ..Default::default()
            };
        }
    }

    pub fn is_dead(&self, seat: u8) -> bool {
        self.damage[seat as usize] >= PLAYER_HEALTH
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

    /// The seat of the player on a tile, if they are still in the dungeon.
    fn player_at(&self, players: Players, x: u8, y: u8) -> Option<u8> {
        players
            .iter()
            .find(|p| (p.x, p.y) == (x, y) && !self.is_out(p))
            .map(|p| p.seat)
    }

    fn is_free(&self, map: &Map, players: Players, x: u8, y: u8) -> bool {
        !map.is_wall(x, y) && self.at(x, y).is_none() && self.player_at(players, x, y).is_none()
    }

    /// Plays the ticks that are due. Calling this late or twice does no harm.
    pub fn catch_up(&mut self, run: &Run, players: Players, due: u32) {
        let map = Map::of(run.room);
        let until = due.min(self.ticks + MAX_TICKS_PER_CALL);
        while self.ticks < until {
            if self.ticks >= CALM_TICKS {
                for i in 0..MAX_MONSTERS {
                    self.act(map, players, i);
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
                self.damage[seat] = PLAYER_HEALTH;
                self.fell_at[seat] = self.ticks + 1;
                self.seized[seat] = true;
                usurer.prey = None;
            }
        }
        self.usurer = usurer;
    }

    /// One slime's turn. It pounces when its wind-up is over; otherwise it
    /// starts one if a player is in reach, or hops closer. After a pounce it
    /// can wind up again on its next turn.
    fn act(&mut self, map: &Map, players: Players, i: usize) {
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
                    slime.wait = SLIME_WINDUP_TICKS;
                }
                // Hopping is slower than the clock: only every other tick.
                None if self.ticks.is_multiple_of(SLIME_STEP_TICKS) => {
                    (slime.x, slime.y) = self.approach(map, players, slime, prey)
                }
                _ => {}
            }
        }
        self.list[i] = slime;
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
            if let Some(seat) = self.player_at(players, x, y) {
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

    /// One step toward a player: along the longer way first, and to the side
    /// when the way straight ahead is blocked. There is no path search, which
    /// keeps a tick cheap. Returns the tile the slime ends on.
    fn approach(
        &self,
        map: &Map,
        players: Players,
        slime: Monster,
        prey: &PlayerState,
    ) -> (u8, u8) {
        use Direction::*;
        let across = if prey.x > slime.x { Right } else { Left };
        let along = if prey.y > slime.y { Down } else { Up };
        let (dx, dy) = (slime.x.abs_diff(prey.x), slime.y.abs_diff(prey.y));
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
    pub fn strike(&mut self, victim: u8, by: u8, tick: u32) -> bool {
        let seat = victim as usize;
        self.damage[seat] += PLAYER_HIT;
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

    /// A player's hit on monster `i`, struck in `direction`. A slime that
    /// lives is thrown one tile back and loses its wind-up. Returns whether
    /// it died.
    pub fn hit(&mut self, map: &Map, players: Players, i: usize, direction: Direction) -> bool {
        let mut slime = self.list[i];
        slime.health -= 1;
        if slime.health > 0 {
            slime.aim = None;
            slime.wait = slime.wait.max(SLIME_WINDUP_TICKS);
            let (x, y) = direction.from(slime.x, slime.y);
            if self.is_free(map, players, x, y) {
                (slime.x, slime.y) = (x, y);
            }
        }
        self.list[i] = slime;
        slime.health == 0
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
