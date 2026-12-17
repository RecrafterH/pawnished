//! The dungeon floors. Each one is a text file that the compiler reads and
//! checks: `#` is wall, `.` is floor, a digit is that seat's spawn, `s` is
//! where a slime waits, `u` is the floor in front of a stall of the Usurer,
//! `m` the floor in front of the Merchant's and `g` the floor in front of
//! the gate.

use crate::{
    constants::{MAX_MONSTERS, MAX_SEATS, MAX_STALLS},
    state::RoomSize,
};

pub struct Map {
    width: u8,
    height: u8,
    /// The text file itself, one line per row.
    tiles: &'static [u8],
    spawns: [(u8, u8); MAX_SEATS],
    slimes: [(u8, u8); MAX_MONSTERS],
    slime_count: usize,
    stalls: [(u8, u8); MAX_STALLS],
    stall_count: usize,
    merchant: (u8, u8),
}

static DUEL: Map = Map::parse(include_bytes!("../maps/old_mint_duel.txt"), 2);
static SQUAD: Map = Map::parse(include_bytes!("../maps/old_mint_squad.txt"), 4);
static FULL: Map = Map::parse(include_bytes!("../maps/old_mint_full.txt"), 8);

impl Map {
    pub fn of(room: RoomSize) -> &'static Map {
        match room {
            RoomSize::Solo | RoomSize::Duel => &DUEL,
            RoomSize::Squad => &SQUAD,
            RoomSize::Full => &FULL,
        }
    }

    fn tile(&self, x: u8, y: u8) -> Option<u8> {
        (x < self.width && y < self.height)
            .then(|| self.tiles[y as usize * (self.width as usize + 1) + x as usize])
    }

    /// Everything outside the map counts as wall.
    pub fn is_wall(&self, x: u8, y: u8) -> bool {
        self.tile(x, y).is_none_or(|tile| tile == b'#')
    }

    pub fn spawn(&self, seat: usize) -> (u8, u8) {
        self.spawns[seat]
    }

    pub fn slimes(&self) -> &[(u8, u8)] {
        &self.slimes[..self.slime_count]
    }

    /// Whether a tile is right in front of the gate.
    pub fn at_gate(&self, x: u8, y: u8) -> bool {
        self.tile(x, y) == Some(b'g')
    }

    /// The floor in front of each of the Usurer's stalls.
    pub fn stalls(&self) -> &[(u8, u8)] {
        &self.stalls[..self.stall_count]
    }

    /// Whether a tile is in front of a stall, or right next to that tile.
    pub fn at_stall(&self, x: u8, y: u8) -> bool {
        self.stalls()
            .iter()
            .any(|&(sx, sy)| x.abs_diff(sx) + y.abs_diff(sy) <= 1)
    }

    /// Whether a tile is in front of the Merchant's stall, or right next to
    /// that tile.
    pub fn at_merchant(&self, x: u8, y: u8) -> bool {
        x.abs_diff(self.merchant.0) + y.abs_diff(self.merchant.1) <= 1
    }

    /// Runs in the compiler only, so a broken map file fails the build.
    const fn parse(tiles: &'static [u8], seats: usize) -> Map {
        let mut width = 0;
        while tiles[width] != b'\n' {
            width += 1;
        }
        let height = tiles.len() / (width + 1);
        assert!(width < 256 && height < 256, "map too large");
        assert!(tiles.len() == height * (width + 1), "rows differ in length");

        let mut spawns = [(0, 0); MAX_SEATS];
        let mut found = 0;
        let mut slimes = [(0, 0); MAX_MONSTERS];
        let mut slime_count = 0;
        let mut stalls = [(0, 0); MAX_STALLS];
        let mut stall_count = 0;
        let mut merchant = (0, 0);
        let mut gate = false;
        let mut i = 0;
        while i < tiles.len() {
            let (x, y) = (i % (width + 1), i / (width + 1));
            let edge = x == 0 || y == 0 || x == width - 1 || y == height - 1;
            match tiles[i] {
                b'\n' => assert!(x == width, "rows differ in length"),
                b'#' => {}
                _ if edge => panic!("the edge must be wall"),
                b'.' => {}
                b's' => {
                    assert!(slime_count < MAX_MONSTERS, "too many monsters");
                    slimes[slime_count] = (x as u8, y as u8);
                    slime_count += 1;
                }
                b'g' => gate = true,
                b'm' => {
                    assert!(merchant.0 == 0, "one merchant per map");
                    merchant = (x as u8, y as u8);
                }
                b'u' => {
                    assert!(stall_count < MAX_STALLS, "too many stalls");
                    stalls[stall_count] = (x as u8, y as u8);
                    stall_count += 1;
                }
                digit @ b'1'..=b'8' => {
                    let seat = (digit - b'1') as usize;
                    assert!(seat < seats && spawns[seat].0 == 0, "unexpected spawn");
                    spawns[seat] = (x as u8, y as u8);
                    found += 1;
                }
                _ => panic!("unknown tile"),
            }
            i += 1;
        }
        assert!(found == seats, "a seat has no spawn");
        assert!(gate, "there is no way to the gate");
        assert!(merchant.0 != 0, "there is no merchant");

        Map {
            width: width as u8,
            height: height as u8,
            tiles,
            spawns,
            slimes,
            slime_count,
            stalls,
            stall_count,
            merchant,
        }
    }
}
