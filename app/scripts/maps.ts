// Writes the maps the program is built with. Each dungeon has one map
// drawn by hand for every shape, in public/assets/maps, and more that are
// put together from its drawn rooms: for those, layouts are tried in a
// shuffled order until enough of them hold up. A map is charted as text:
// walls from the collision layer, hero spawns in seat order, the lairs, the
// places where a chest may stand, the floor in front of the Usurer's stalls,
// of the Merchant's stall, of the master's place and of every place the gate
// may stand, and the floor that burns. Also written are the list of maps the
// program is built with and what the page needs to draw the ones put
// together. Run `pnpm maps` after a map or a room changes, then
// `anchor run test`.
import { readFileSync, writeFileSync } from "node:fs";
import { compose, type Frame, type Marker, type Room, type Tiled } from "../src/game/compose";

type Tile = { x: number; y: number };
const TILE = 32;

/**
 * The sizes a map comes in, with what the program expects of each: the
 * seats, the monsters a run wakes, the lairs they have to wake in and the
 * chests it puts out. A size has a few shapes, and of each shape one map
 * drawn by hand and so many put together from rooms. Their order here is
 * the order the program has them in.
 */
const SIZES = [
  {
    size: "small",
    seats: 2,
    slimes: 10,
    lairs: 16,
    chests: 2,
    gates: 2,
    shapes: { "2x2": 8, "2x3": 6, plus: 6 },
  },
  {
    size: "middle",
    seats: 4,
    slimes: 22,
    lairs: 32,
    chests: 4,
    gates: 2,
    shapes: { "3x3": 6, "3x3_arch": 4 },
  },
  {
    size: "large",
    seats: 8,
    slimes: 30,
    lairs: 48,
    chests: 8,
    gates: 4,
    shapes: { "4x4": 4, "4x4_cross": 0 },
  },
];
/** What the program has room for on one map. */
const [MAX_LAIRS, MAX_CHEST_SPOTS, MAX_STALLS] = [48, 24, 4];
/** How far a lair we add keeps from where a hero comes down and from every gate. */
const LAIR_DISTANCE = 6;
/**
 * The dungeons, and what in the hazard layer of each burns whoever stands
 * in it, by its number in the dungeon's own tiles: molten gold under the
 * Old Mint, where the water does not, and lava and fire in the Hoard.
 */
const DUNGEONS: Record<string, number[]> = {
  old_mint: [17],
  blackwood: [],
  dragons_hoard: [15, 17],
};
/** On the three maps we added spawns to, only the unmarked ones and the slimes' are lairs. */
const OURS = new Set(["old_mint_2x2", "old_mint_3x3", "old_mint_4x4"]);
const SLIMES = new Set([undefined, "slime", "gilded_slime"]);

const file = (path: string) => new URL(path, import.meta.url);
const read = <T>(path: string): T => JSON.parse(readFileSync(file(path), "utf8"));

/** As many of a list as fit, taken evenly from all of it. */
const spread = <T>(all: T[], fit: number): T[] =>
  all.length <= fit
    ? all
    : Array.from({ length: fit }, (_, i) => all[Math.floor((i * all.length) / fit)]);

/**
 * Spawns are drawn in the map's corners. Seats go to opposite corners first,
 * so that two players start as far apart as four do.
 */
function seatOrder(spawns: Tile[], width: number, height: number): Tile[] {
  const corners = [
    [false, false],
    [true, true],
    [true, false],
    [false, true],
  ].map(([right, bottom]) =>
    spawns.filter((s) => s.x >= width / 2 === right && s.y >= height / 2 === bottom),
  );
  return [...corners.map((c) => c[0]), ...corners.map((c) => c[1])].filter(Boolean);
}

/**
 * The floor in front of the gate is `g` where it is drawn first, and `h`,
 * `i` and `j` in front of the other places it may stand. The doorway of
 * each is `G`, `H`, `I` and `J`: wall in a run whose gate stands there,
 * open floor in every other.
 */
const SILLS = "ghij";
const bodyOf = (sill: string) => sill.toUpperCase();

type Size = (typeof SIZES)[number];

/** Charts a map for the program. Throws if the map does not hold up. */
function chart(drawn: string, map: Tiled, burning: number[], size: Size): string {
  const { seats, gates: places } = size;
  const { width, height } = map;
  const layer = (name: string) => map.layers.find((l) => l.name === name)!;
  const tileOf = (m: Marker): Tile => ({ x: Math.floor(m.x / TILE), y: Math.floor(m.y / TILE) });

  const collision = layer("collision").data!;
  const rows: string[][] = Array.from({ length: height }, (_, y) =>
    Array.from({ length: width }, (_, x) => (collision[y * width + x] ? "#" : ".")),
  );
  const markers = layer("markers").objects!;
  // The gate stands against the wall, and whoever leaves stands on the
  // floor right below it.
  const doors = [
    ...markers.filter((m) => m.type === "exit_gate"),
    ...markers.filter((m) => m.type === "exit_gate_candidate"),
  ];
  if (doors.length !== places) throw new Error(`${drawn}: ${doors.length} gates, not ${places}`);
  const tilesOf = (spot: Marker): Tile[] => {
    const from = tileOf(spot);
    const [across, down] = [spot.width / TILE, spot.height / TILE];
    return Array.from({ length: across * down }, (_, i) => ({
      x: from.x + (i % across),
      y: from.y + Math.floor(i / across),
    }));
  };
  for (const spot of doors) tilesOf(spot).forEach(({ x, y }) => (rows[y][x] = "."));
  const sills = doors.map((door) => tilesOf({ ...door, y: door.y + door.height, height: TILE }));
  const nextTo = (a: Tile, b: Tile) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y) <= 1;
  const put = (tile: Tile, mark: string) => {
    if (rows[tile.y][tile.x] !== ".") {
      throw new Error(`${drawn}: (${tile.x}, ${tile.y}) is taken, cannot put "${mark}" there`);
    }
    rows[tile.y][tile.x] = mark;
  };

  const spawns = markers.filter((m) => m.type === "player_spawn").map(tileOf);
  const heroes = seatOrder(spawns, width, height).slice(0, seats);
  if (heroes.length < seats)
    throw new Error(`${drawn}: ${heroes.length} spawns for ${seats} seats`);
  heroes.forEach((tile, seat) => put(tile, String(seat + 1)));

  const [press] = markers.filter((m) => m.type === "boss_spawn").map(tileOf);
  if (!press) throw new Error(`${drawn}: no place for the dungeon's master`);
  put(press, "p");
  // The Dragon lies on the floor around his place as well.
  const body = [press];
  if (drawn.startsWith("dragons_hoard"))
    for (const y of [press.y - 1, press.y, press.y + 1])
      for (const x of [press.x - 1, press.x, press.x + 1])
        if (rows[y][x] === ".") {
          rows[y][x] = "P";
          body.push({ x, y });
        }
  const free = ({ x, y }: Tile) => rows[y][x] === ".";

  const lairs = markers
    .filter((m) => m.type === "monster_spawn")
    .filter(
      (m) =>
        !OURS.has(drawn) ||
        SLIMES.has(m.properties?.find((p) => p.name === "kind")?.value as string),
    )
    .map(tileOf)
    // No monster waits where it would stand at a hero's way out, wherever the gate is.
    .filter((lair) => !sills.flat().some((sill) => nextTo(lair, sill)))
    // Nor where a hero comes down, or under the Dragon.
    .filter(free);
  const slimes = spread(lairs, MAX_LAIRS);
  slimes.forEach((tile) => put(tile, "s"));

  const stalls = markers.filter((m) => m.type === "usurer_stall").map(tileOf);
  if (stalls.length === 0 || stalls.length > MAX_STALLS)
    throw new Error(`${drawn}: ${stalls.length} stalls`);
  stalls.forEach((tile) => put(tile, "u"));

  const [merchant] = markers.filter((m) => m.type === "merchant").map(tileOf);
  if (!merchant) throw new Error(`${drawn}: no merchant`);
  put(merchant, "m");

  const chests = spread(
    markers
      .filter((m) => m.type === "chest")
      .map(tileOf)
      .filter(free),
    MAX_CHEST_SPOTS,
  );
  if (chests.length < size.chests)
    throw new Error(`${drawn}: ${chests.length} places for ${size.chests} chests`);
  chests.forEach((tile) => put(tile, "c"));

  sills.forEach((sill, i) => {
    sill.forEach((tile) => put(tile, SILLS[i]));
    tilesOf(doors[i]).forEach((tile) => put(tile, bodyOf(SILLS[i])));
  });

  // What burns is floor like any other: it only costs whoever stands in it.
  const hazard = map.layers.find((l) => l.name === "hazard")?.data ?? [];
  hazard.forEach((gid, i) => {
    const [x, y] = [i % width, Math.floor(i / width)];
    if (burning.includes(gid) && rows[y][x] === ".") rows[y][x] = "~";
  });

  // A map drawn with few lairs gets more, on open floor that can be walked to with the gate
  // anywhere, away from where the heroes come down and from each gate, and as far from the
  // lairs it has as can be.
  const open = new Set<string>();
  const walk = [heroes[0]];
  while (walk.length > 0) {
    const { x, y } = walk.pop()!;
    if (!"123456789.~su".includes(rows[y][x]) || open.has(`${x},${y}`)) continue;
    open.add(`${x},${y}`);
    walk.push({ x: x + 1, y }, { x: x - 1, y }, { x, y: y + 1 }, { x, y: y - 1 });
  }
  const apart = (a: Tile, b: Tile) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y);
  const clear = ({ x, y }: Tile) =>
    [-1, 0, 1].every((dy) => [-1, 0, 1].every((dx) => ".~s".includes(rows[y + dy][x + dx])));
  const keepOff = [...heroes, ...sills.flat()];
  const spare = [...open]
    .map((at) => at.split(",").map(Number))
    .map(([x, y]) => ({ x, y }))
    .filter((tile) => rows[tile.y][tile.x] === "." && clear(tile))
    .filter((tile) => keepOff.every((other) => apart(tile, other) >= LAIR_DISTANCE))
    .sort((a, b) => a.y - b.y || a.x - b.x);
  while (slimes.length < size.lairs && spare.length > 0) {
    const room = (tile: Tile) => Math.min(...slimes.map((lair) => apart(tile, lair)));
    const next = spare.reduce((best, tile) => (room(tile) > room(best) ? tile : best));
    spare.splice(spare.indexOf(next), 1);
    put(next, "s");
    slimes.push(next);
  }
  if (slimes.length < size.lairs)
    throw new Error(`${drawn}: ${slimes.length} lairs, not ${size.lairs}`);

  // Wherever the gate stands, the edge has to be wall, and every spawn, stall and the gate has to
  // be within reach of seat 1, with a chest on every place for one and the Mintmaster asleep at
  // his press: nothing walks through either.
  sills.forEach((gate, i) => {
    const solid = `#cpP${bodyOf(SILLS[i])}`;
    const reached = new Set<string>();
    const queue = [heroes[0]];
    while (queue.length > 0) {
      const { x, y } = queue.pop()!;
      if (rows[y]?.[x] === undefined) throw new Error(`${drawn}: the edge is open at (${x}, ${y})`);
      if (solid.includes(rows[y][x]) || reached.has(`${x},${y}`)) continue;
      reached.add(`${x},${y}`);
      queue.push({ x: x + 1, y }, { x: x - 1, y }, { x, y: y + 1 }, { x, y: y - 1 });
    }
    const cutOff = [...heroes, ...slimes, ...stalls, merchant, ...gate].filter(
      (t) => !reached.has(`${t.x},${t.y}`),
    );
    if (cutOff.length > 0)
      throw new Error(`${drawn}, gate ${i}: no way to ${JSON.stringify(cutOff)}`);
    const beside = ({ x, y }: Tile) => [
      `${x + 1},${y}`,
      `${x - 1},${y}`,
      `${x},${y + 1}`,
      `${x},${y - 1}`,
    ];
    const within = (tile: Tile) => beside(tile).some((next) => reached.has(next));
    const shutIn = chests.filter((chest) => !within(chest));
    if (!body.some(within)) shutIn.push(press);
    if (shutIn.length > 0)
      throw new Error(
        `${drawn}, gate ${i}: no way to the chests or the master at ${JSON.stringify(shutIn)}`,
      );
  });

  return rows.map((row) => row.join("")).join("\n") + "\n";
}

/** The same shuffle every time, so that the maps only change when the rooms do. */
function shuffled<T>(all: T[], seed: string): T[] {
  let state = [...seed].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) >>> 0, 7);
  const next = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0) / 2 ** 32;
  const out = [...all];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(next() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** A dungeon's rooms as the kit has them: with a plan that marks the spawns and alcoves. */
type Planned = Omit<Room, "spawns" | "alcoves"> & { plan: string[] };
type Kit = { rooms: Record<string, Planned>; pools: Record<string, number[][]> };

const frames = read<Record<string, Frame>>("kit/frames.json");
const dungeons: Record<string, unknown> = {};
const listed: string[] = [];
for (const [dungeon, burning] of Object.entries(DUNGEONS)) {
  const { rooms: planned, pools } = read<Kit>(`kit/${dungeon}.json`);
  const names = Object.keys(planned);
  // A plan leaves out the wall around a room, so its marks are a tile further in.
  const marked = (plan: string[], mark: string) =>
    plan.flatMap((row, y) =>
      [...row].flatMap((tile, x) => (tile === mark ? [[x + 1, y + 1]] : [])),
    );
  const rooms: Record<string, Room> = Object.fromEntries(
    Object.entries(planned).map(([name, { plan, ...room }]) => [
      name,
      { ...room, spawns: marked(plan, "S"), alcoves: marked(plan, "@") } as Room,
    ]),
  );
  const sheets = {
    rooms: read<Tiled>(`../public/assets/maps/${dungeon}_rooms.tmj`),
    halls: read<Tiled>(`../public/assets/maps/${dungeon}_halls.tmj`),
  };
  const layouts: Record<string, { frame: string; rooms: string[] }> = {};
  const maps: Record<string, [name: string, gate: number][]> = {};
  const save = (name: string, text: string) => {
    writeFileSync(file(`../../programs/pawnished/maps/${name}.txt`), text);
  };

  for (const size of SIZES) {
    const ofSize: string[] = [];
    for (const shape of Object.keys(size.shapes)) {
      const name = `${dungeon}_${shape}`;
      save(name, chart(name, read<Tiled>(`../public/assets/maps/${name}.tmj`), burning, size));
      ofSize.push(name);
    }
    for (const [shape, wanted] of Object.entries(size.shapes)) {
      let kept = 0;
      for (const pick of shuffled(pools[shape], `${dungeon} ${shape}`)) {
        if (kept === wanted) break;
        const name = `${dungeon}_${shape}_${kept + 1}`;
        const layout = pick.map((i) => names[i]);
        try {
          const { drawn } = compose(dungeon, sheets, rooms, frames[shape], layout);
          save(name, chart(name, drawn, burning, size));
        } catch {
          continue;
        }
        layouts[name] = { frame: shape, rooms: layout };
        ofSize.push(name);
        kept++;
      }
      if (kept < wanted) throw new Error(`${dungeon}: only ${kept} maps of ${shape} hold up`);
    }
    maps[size.size] = ofSize.flatMap((name) =>
      Array.from({ length: size.gates }, (_, gate): [string, number] => [name, gate]),
    );
    const entries = maps[size.size].map(
      ([name, gate]) =>
        `    Map::parse(include_bytes!("../maps/${name}.txt"), ${size.size.toUpperCase()}, ${gate}),`,
    );
    // A run keeps its map as one byte.
    if (entries.length > 256) throw new Error(`${dungeon}: too many ${size.size} maps`);
    const title = `${dungeon}_${size.size}`.toUpperCase();
    listed.push(
      `#[rustfmt::skip]\npub static ${title}: [Map; ${entries.length}] = [\n${entries.join("\n")}\n];\n`,
    );
    console.log(`${dungeon}, ${size.size}: ${ofSize.length} maps`);
  }
  const used = new Set(Object.values(layouts).flatMap((layout) => layout.rooms));
  dungeons[dungeon] = {
    rooms: Object.fromEntries(Object.entries(rooms).filter(([name]) => used.has(name))),
    layouts,
    maps,
  };
}

writeFileSync(file("../src/game/kit.json"), JSON.stringify({ frames, dungeons }));
writeFileSync(
  file("../../programs/pawnished/src/drawn.rs"),
  `//! Written by \`pnpm maps\`: the maps of every dungeon in each of their
//! sizes, each map once for every place it has for the gate.

use crate::map::{Map, LARGE, MIDDLE, SMALL};

${listed.join("\n")}`,
);
