//! The dungeon floors. Each one is a text file that the compiler reads and
//! checks: `#` is wall, `.` is floor, a digit is that seat's spawn and `s` is
//! where a slime waits.

use crate::{
    constants::{MAX_MONSTERS, MAX_SEATS},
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

    /// Everything outside the map counts as wall.
    pub fn is_wall(&self, x: u8, y: u8) -> bool {
        x >= self.width
            || y >= self.height
            || self.tiles[y as usize * (self.width as usize + 1) + x as usize] == b'#'
    }

    pub fn spawn(&self, seat: usize) -> (u8, u8) {
        self.spawns[seat]
    }

    pub fn slimes(&self) -> &[(u8, u8)] {
        &self.slimes[..self.slime_count]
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

        Map {
            width: width as u8,
            height: height as u8,
            tiles,
            spawns,
            slimes,
            slime_count,
        }
    }
}
