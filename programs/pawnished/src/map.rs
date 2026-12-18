//! The dungeon floors. Every dungeon has a few for each size of room, and
//! the oracle's draw picks the one a run is played on, so nobody knows the
//! way before they are down there. Each is a text file that the compiler
//! reads and checks: `#` is wall, `.` is floor, a digit is that seat's
//! spawn, `s` is a lair where a monster may wait, `c` a place where a chest
//! may stand, `u` is the floor in front of a stall of the Usurer, `m` the
//! floor in front of the Merchant's, `p` the floor where the dungeon's
//! master sleeps, which under the Old Mint is in front of the coin press,
//! `g` the floor in front of the gate, and `~` floor that burns whoever
//! stands on it: molten gold, lava.
//!
//! The gate does not stand in the same place in every run either. A map
//! has one or three more places for it: `h`, `i` and `j` are the floor in
//! front of those, and `H`, `I` and `J` the doorway each would fill. The
//! draw picks the place along with the map, so each place makes a map of
//! its own here, and with its gate elsewhere a doorway is open floor.

use crate::{
    constants::{MAX_CHESTS, MAX_CHEST_SPOTS, MAX_LAIRS, MAX_MONSTERS, MAX_SEATS, MAX_STALLS},
    state::{Dungeon, RoomSize, Run},
};

pub struct Map {
    width: u8,
    height: u8,
    /// The text file itself, one line per row.
    tiles: &'static [u8],
    spawns: [(u8, u8); MAX_SEATS],
    lairs: [(u8, u8); MAX_LAIRS],
    lair_count: usize,
    /// How many slimes a run wakes. There are more lairs than that, so no
    /// two runs need look the same.
    slimes: usize,
    chest_spots: [(u8, u8); MAX_CHEST_SPOTS],
    chest_spot_count: usize,
    /// How many chests a run puts out, on as many of those places.
    chests: usize,
    stalls: [(u8, u8); MAX_STALLS],
    stall_count: usize,
    merchant: (u8, u8),
    press: (u8, u8),
    gate: (u8, u8),
    /// What the file has on the floor in front of this map's gate.
    sill: u8,
}

/// The seats, the slimes and the chests of a small map, a middle one and a
/// large one. Every map of one size has the same, in every dungeon: what a
/// run can pay is put into its escrow before the draw picks its map.
const SMALL: (usize, usize, usize) = (2, 7, 2);
const MIDDLE: (usize, usize, usize) = (4, 17, 4);
const LARGE: (usize, usize, usize) = (8, 24, 8);

macro_rules! drawn {
    ($name:literal) => {
        include_bytes!(concat!("../maps/", $name, ".txt"))
    };
}

/// The maps of one size in a dungeon, each with its gate in every place
/// it has for one: two places on the small and the middle maps, four on
/// the large.
const fn small(a: &'static [u8], b: &'static [u8], c: &'static [u8]) -> [Map; 6] {
    [
        Map::parse(a, SMALL, 0),
        Map::parse(a, SMALL, 1),
        Map::parse(b, SMALL, 0),
        Map::parse(b, SMALL, 1),
        Map::parse(c, SMALL, 0),
        Map::parse(c, SMALL, 1),
    ]
}

const fn middle(a: &'static [u8], b: &'static [u8]) -> [Map; 4] {
    [
        Map::parse(a, MIDDLE, 0),
        Map::parse(a, MIDDLE, 1),
        Map::parse(b, MIDDLE, 0),
        Map::parse(b, MIDDLE, 1),
    ]
}

const fn large(a: &'static [u8], b: &'static [u8]) -> [Map; 8] {
    [
        Map::parse(a, LARGE, 0),
        Map::parse(a, LARGE, 1),
        Map::parse(a, LARGE, 2),
        Map::parse(a, LARGE, 3),
        Map::parse(b, LARGE, 0),
        Map::parse(b, LARGE, 1),
        Map::parse(b, LARGE, 2),
        Map::parse(b, LARGE, 3),
    ]
}

static OLD_MINT_SMALL: [Map; 6] = small(
    drawn!("old_mint_2x2"),
    drawn!("old_mint_2x3"),
    drawn!("old_mint_plus"),
);
static OLD_MINT_MIDDLE: [Map; 4] = middle(drawn!("old_mint_3x3"), drawn!("old_mint_3x3_arch"));
static OLD_MINT_LARGE: [Map; 8] = large(drawn!("old_mint_4x4"), drawn!("old_mint_4x4_cross"));
static BLACKWOOD_SMALL: [Map; 6] = small(
    drawn!("blackwood_2x2"),
    drawn!("blackwood_2x3"),
    drawn!("blackwood_plus"),
);
static BLACKWOOD_MIDDLE: [Map; 4] = middle(drawn!("blackwood_3x3"), drawn!("blackwood_3x3_arch"));
static BLACKWOOD_LARGE: [Map; 8] = large(drawn!("blackwood_4x4"), drawn!("blackwood_4x4_cross"));
static HOARD_SMALL: [Map; 6] = small(
    drawn!("dragons_hoard_2x2"),
    drawn!("dragons_hoard_2x3"),
    drawn!("dragons_hoard_plus"),
);
static HOARD_MIDDLE: [Map; 4] = middle(
    drawn!("dragons_hoard_3x3"),
    drawn!("dragons_hoard_3x3_arch"),
);
static HOARD_LARGE: [Map; 8] = large(
    drawn!("dragons_hoard_4x4"),
    drawn!("dragons_hoard_4x4_cross"),
);

impl Map {
    /// The maps a room of this size can be played on in a dungeon.
    pub fn layouts(dungeon: Dungeon, room: RoomSize) -> &'static [Map] {
        match (dungeon, room) {
            (Dungeon::OldMint, RoomSize::Solo | RoomSize::Duel) => &OLD_MINT_SMALL,
            (Dungeon::OldMint, RoomSize::Squad) => &OLD_MINT_MIDDLE,
            (Dungeon::OldMint, RoomSize::Full) => &OLD_MINT_LARGE,
            (Dungeon::Blackwood, RoomSize::Solo | RoomSize::Duel) => &BLACKWOOD_SMALL,
            (Dungeon::Blackwood, RoomSize::Squad) => &BLACKWOOD_MIDDLE,
            (Dungeon::Blackwood, RoomSize::Full) => &BLACKWOOD_LARGE,
            (Dungeon::Hoard, RoomSize::Solo | RoomSize::Duel) => &HOARD_SMALL,
            (Dungeon::Hoard, RoomSize::Squad) => &HOARD_MIDDLE,
            (Dungeon::Hoard, RoomSize::Full) => &HOARD_LARGE,
        }
    }

    /// The map a run is played on. Before the draw it is the first of its
    /// size, which has the same slimes and chests as the one drawn.
    pub fn of(run: &Run) -> &'static Map {
        &Self::layouts(run.dungeon, run.room)[run.layout as usize]
    }

    /// What a tile is with the gate where this map has it: the floor in
    /// front of it is `g`, its doorway is wall, and the other places for a
    /// gate are open floor. Nothing outside the map.
    pub fn tile(&self, x: u8, y: u8) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let drawn = self.tiles[y as usize * (self.width as usize + 1) + x as usize];
        Some(match drawn {
            b'g'..=b'j' if drawn == self.sill => b'g',
            b'H'..=b'J' if drawn.to_ascii_lowercase() == self.sill => b'#',
            b'g'..=b'j' | b'H'..=b'J' => b'.',
            _ => drawn,
        })
    }

    /// Everything outside the map counts as wall.
    pub fn is_wall(&self, x: u8, y: u8) -> bool {
        self.tile(x, y).is_none_or(|tile| tile == b'#')
    }

    pub fn spawn(&self, seat: usize) -> (u8, u8) {
        self.spawns[seat]
    }

    pub fn lairs(&self) -> &[(u8, u8)] {
        &self.lairs[..self.lair_count]
    }

    pub fn slimes(&self) -> usize {
        self.slimes
    }

    pub fn chest_spots(&self) -> &[(u8, u8)] {
        &self.chest_spots[..self.chest_spot_count]
    }

    pub fn chests(&self) -> usize {
        self.chests
    }

    /// Where the dungeon's master sleeps: under the Old Mint, in front of the coin press.
    pub fn press(&self) -> (u8, u8) {
        self.press
    }

    /// Whether a tile burns whoever stands on it.
    pub fn burns(&self, x: u8, y: u8) -> bool {
        self.tile(x, y) == Some(b'~')
    }

    /// How far a tile is from the gate, in steps.
    pub fn from_gate(&self, x: u8, y: u8) -> u8 {
        x.abs_diff(self.gate.0) + y.abs_diff(self.gate.1)
    }

    /// Whether a tile is right in front of the gate.
    pub fn at_gate(&self, x: u8, y: u8) -> bool {
        self.tile(x, y) == Some(b'g')
    }

    /// Whether a tile is one a hero leaves from, or right next to one. No
    /// monster steps there, so nothing can wall a hero out of the gate.
    pub fn by_gate(&self, x: u8, y: u8) -> bool {
        let around = [(x, y), (x + 1, y), (x, y + 1)];
        let before = [(x.wrapping_sub(1), y), (x, y.wrapping_sub(1))];
        around
            .iter()
            .chain(&before)
            .any(|&(x, y)| self.at_gate(x, y))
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
    const fn parse(tiles: &'static [u8], size: (usize, usize, usize), place: u8) -> Map {
        let (seats, slimes, chests) = size;
        let sill = b'g' + place;
        let mut width = 0;
        while tiles[width] != b'\n' {
            width += 1;
        }
        let height = tiles.len() / (width + 1);
        assert!(width < 256 && height < 256, "map too large");
        assert!(tiles.len() == height * (width + 1), "rows differ in length");

        let mut spawns = [(0, 0); MAX_SEATS];
        let mut found = 0;
        let mut lairs = [(0, 0); MAX_LAIRS];
        let mut lair_count = 0;
        let mut chest_spots = [(0, 0); MAX_CHEST_SPOTS];
        let mut chest_spot_count = 0;
        let mut stalls = [(0, 0); MAX_STALLS];
        let mut stall_count = 0;
        let mut merchant = (0, 0);
        let mut press = (0, 0);
        let mut gate = (0, 0);
        let mut i = 0;
        while i < tiles.len() {
            let (x, y) = (i % (width + 1), i / (width + 1));
            let edge = x == 0 || y == 0 || x == width - 1 || y == height - 1;
            match tiles[i] {
                b'\n' => assert!(x == width, "rows differ in length"),
                b'#' => {}
                _ if edge => panic!("the edge must be wall"),
                b'.' | b'~' => {}
                b's' => {
                    assert!(lair_count < MAX_LAIRS, "too many lairs");
                    lairs[lair_count] = (x as u8, y as u8);
                    lair_count += 1;
                }
                b'c' => {
                    assert!(chest_spot_count < MAX_CHEST_SPOTS, "too many chests");
                    chest_spots[chest_spot_count] = (x as u8, y as u8);
                    chest_spot_count += 1;
                }
                b'p' => {
                    assert!(press.0 == 0, "one coin press per map");
                    press = (x as u8, y as u8);
                }
                b'g'..=b'j' => {
                    if tiles[i] == sill {
                        gate = (x as u8, y as u8);
                    }
                }
                b'H'..=b'J' => {}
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
        assert!(gate.0 != 0, "there is no way to the gate");
        assert!(merchant.0 != 0, "there is no merchant");
        assert!(press.0 != 0, "there is no coin press");
        assert!(slimes <= MAX_MONSTERS, "too many monsters");
        assert!(slimes <= lair_count, "a slime has no lair");
        assert!(chests <= MAX_CHESTS, "too many chests");
        assert!(chests <= chest_spot_count, "a chest has no place");

        Map {
            width: width as u8,
            height: height as u8,
            tiles,
            spawns,
            lairs,
            lair_count,
            slimes,
            chest_spots,
            chest_spot_count,
            chests,
            stalls,
            stall_count,
            merchant,
            press,
            gate,
            sill,
        }
    }
}
