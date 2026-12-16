//! The monsters of a run and what they do to its players. For now they are
//! all Gilded Slimes: they hop after the nearest player and pounce.

use std::cmp::Ordering::{Equal, Greater, Less};

use anchor_lang::prelude::*;

use crate::{
    constants::*,
    map::Map,
    state::{Direction, PlayerState},
};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default, InitSpace)]
pub struct Monster {
    pub x: u8,
    pub y: u8,
    /// Hits it can still take. Zero means dead, or a slot never used.
    pub health: u8,
    /// Ticks until its wind-up is over, or until it has shaken off a hit.
    pub wait: u8,
    /// Set while it winds up: the direction it will pounce in.
    pub aim: Option<Direction>,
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
    pub fn catch_up(&mut self, map: &Map, players: Players, due: u32) {
        let until = due.min(self.ticks + MAX_TICKS_PER_CALL);
        while self.ticks < until {
            if self.ticks >= CALM_TICKS {
                for i in 0..MAX_MONSTERS {
                    self.act(map, players, i);
                }
            }
            self.ticks += 1;
        }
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
            }
        } else if let Some(prey) = self.nearest(players, slime) {
            match aim(map, slime, prey) {
                Some(direction) if ready => {
                    slime.aim = Some(direction);
                    slime.wait = SLIME_WINDUP_TICKS;
                }
                Some(_) => {}
                None => (slime.x, slime.y) = self.approach(map, players, slime, prey),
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
