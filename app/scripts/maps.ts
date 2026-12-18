// Writes the maps the program is built with from the drawn maps in
// public/assets/maps: walls from the collision layer, hero spawns in seat
// order, the slime spawns, the places where a chest may stand, the floor in
// front of the Usurer's stalls, of the Merchant's stall, of the Mintmaster's
// press and of every place the gate may stand, and the floor that burns. Run `pnpm maps` after a map
// changes, then `anchor run test`.
import { readFileSync, writeFileSync } from "node:fs";

type Marker = {
  type: string;
  x: number;
  y: number;
  width: number;
  height: number;
  properties?: { name: string; value: unknown }[];
};
type Layer = { name: string; data?: number[]; objects?: Marker[] };
type Drawn = { width: number; height: number; tilewidth: number; layers: Layer[] };
type Tile = { x: number; y: number };

/**
 * The drawn maps, by dungeon and shape. A shape seats a room size: the small
 * ones a duel or a hero alone, the middle ones a squad, the large ones a
 * full room. The program is built with one text file for each, under the
 * same name. On the three maps we added spawns to, only the unmarked ones
 * and the slimes' are lairs; on the others every monster's is.
 */
const SHAPES = [
  { shape: "2x2", seats: 2, gates: 2 },
  { shape: "2x3", seats: 2, gates: 2 },
  { shape: "plus", seats: 2, gates: 2 },
  { shape: "3x3", seats: 4, gates: 2 },
  { shape: "3x3_arch", seats: 4, gates: 2 },
  { shape: "4x4", seats: 8, gates: 4 },
  { shape: "4x4_cross", seats: 8, gates: 4 },
];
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
const OURS = new Set(["old_mint_2x2", "old_mint_3x3", "old_mint_4x4"]);
const MAPS = Object.entries(DUNGEONS).flatMap(([dungeon, burning]) =>
  SHAPES.map(({ shape, ...rest }) => ({ drawn: `${dungeon}_${shape}`, burning, ...rest })),
);
const SLIMES = new Set([undefined, "slime", "gilded_slime"]);

const file = (path: string) => new URL(path, import.meta.url);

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
 * The floor in front of the gate is `g` where it is drawn, and `h`, `i` and
 * `j` in front of the other places it may stand. Those are drawn as open
 * floor, `H`, `I` and `J` here: wall in a run whose gate stands there.
 */
const SILLS = "ghij";
const bodyOf = (sill: string) => sill.toUpperCase();

for (const { drawn, burning, seats, gates: places } of MAPS) {
  const map: Drawn = JSON.parse(readFileSync(file(`../public/assets/maps/${drawn}.tmj`), "utf8"));
  const { width, height } = map;
  const layer = (name: string) => map.layers.find((l) => l.name === name)!;
  const tileOf = (m: Marker): Tile => ({
    x: Math.floor(m.x / map.tilewidth),
    y: Math.floor(m.y / map.tilewidth),
  });

  const collision = layer("collision").data!;
  const rows: string[][] = Array.from({ length: height }, (_, y) =>
    Array.from({ length: width }, (_, x) => (collision[y * width + x] ? "#" : ".")),
  );
  const markers = layer("markers").objects!;
  // The gate stands in the wall, and whoever leaves stands on the floor
  // right below it. Where it could stand instead is drawn as open floor.
  const doors = [
    ...markers.filter((m) => m.type === "exit_gate"),
    ...markers.filter((m) => m.type === "exit_gate_candidate"),
  ];
  if (doors.length !== places) throw new Error(`${drawn}: ${doors.length} gates, not ${places}`);
  const tilesOf = (spot: Marker): Tile[] => {
    const from = tileOf(spot);
    const [across, down] = [spot.width / map.tilewidth, spot.height / map.tilewidth];
    return Array.from({ length: across * down }, (_, i) => ({
      x: from.x + (i % across),
      y: from.y + Math.floor(i / across),
    }));
  };
  for (const spot of doors.slice(1)) tilesOf(spot).forEach(({ x, y }) => (rows[y][x] = "."));
  const sills = doors.map((door) =>
    tilesOf({ ...door, y: door.y + door.height, height: map.tilewidth }),
  );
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

  const slimes = markers
    .filter((m) => m.type === "monster_spawn")
    .filter(
      (m) =>
        !OURS.has(drawn) ||
        SLIMES.has(m.properties?.find((p) => p.name === "kind")?.value as string),
    )
    .map(tileOf)
    // No monster waits where it would stand at a hero's way out, wherever the gate is.
    .filter((lair) => !sills.flat().some((sill) => nextTo(lair, sill)));
  slimes.forEach((tile) => put(tile, "s"));

  const stalls = markers.filter((m) => m.type === "usurer_stall").map(tileOf);
  stalls.forEach((tile) => put(tile, "u"));

  const [merchant] = markers.filter((m) => m.type === "merchant").map(tileOf);
  if (!merchant) throw new Error(`${drawn}: no merchant`);
  put(merchant, "m");

  const [press] = markers.filter((m) => m.type === "boss_spawn").map(tileOf);
  if (!press) throw new Error(`${drawn}: no place for the Mintmaster`);
  put(press, "p");

  const chests = markers.filter((m) => m.type === "chest").map(tileOf);
  chests.forEach((tile) => put(tile, "c"));

  sills.forEach((sill, i) => {
    sill.forEach((tile) => put(tile, SILLS[i]));
    if (i > 0) tilesOf(doors[i]).forEach((tile) => put(tile, bodyOf(SILLS[i])));
  });

  // What burns is floor like any other: it only costs whoever stands in it.
  const hazard = map.layers.find((l) => l.name === "hazard")?.data ?? [];
  hazard.forEach((gid, i) => {
    const [x, y] = [i % width, Math.floor(i / width)];
    if (burning.includes(gid) && rows[y][x] === ".") rows[y][x] = "~";
  });

  // Wherever the gate stands, the edge has to be wall, and every spawn, stall and the gate has to
  // be within reach of seat 1, with a chest on every place for one and the Mintmaster asleep at
  // his press: nothing walks through either.
  sills.forEach((gate, i) => {
    const solid = `#cp${i > 0 ? bodyOf(SILLS[i]) : ""}`;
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
    const shutIn = [...chests, press].filter(
      (tile) => !beside(tile).some((next) => reached.has(next)),
    );
    if (shutIn.length > 0)
      throw new Error(
        `${drawn}, gate ${i}: no way to the chests or the press at ${JSON.stringify(shutIn)}`,
      );
  });

  const text = rows.map((row) => row.join("")).join("\n") + "\n";
  writeFileSync(file(`../../programs/pawnished/maps/${drawn}.txt`), text);
  console.log(
    `${drawn}: ${width}x${height}, seats ${heroes.length}, slimes ${slimes.length}, stalls ${stalls.length}, chests ${chests.length}`,
  );
}
