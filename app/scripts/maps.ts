// Writes the maps the program is built with from the drawn maps in
// public/assets/maps: walls from the collision layer, hero spawns in seat
// order, the slime spawns, the places where a chest may stand, the floor in
// front of the Usurer's stalls, of the Merchant's stall, of the Mintmaster's
// press and of the gate. Run `pnpm maps` after a map changes, then
// `anchor run test`.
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
  { shape: "2x2", seats: 2 },
  { shape: "2x3", seats: 2 },
  { shape: "plus", seats: 2 },
  { shape: "3x3", seats: 4 },
  { shape: "3x3_arch", seats: 4 },
  { shape: "4x4", seats: 8 },
  { shape: "4x4_cross", seats: 8 },
];
const DUNGEONS = ["old_mint", "blackwood"];
const OURS = new Set(["old_mint_2x2", "old_mint_3x3", "old_mint_4x4"]);
const MAPS = DUNGEONS.flatMap((dungeon) =>
  SHAPES.map(({ shape, seats }) => ({ drawn: `${dungeon}_${shape}`, seats })),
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

for (const { drawn, seats } of MAPS) {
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
  // Where the gate could have stood instead is drawn as open floor, so it is open floor.
  for (const spot of markers.filter((m) => m.type === "exit_gate_candidate")) {
    const from = tileOf(spot);
    for (let y = from.y; y < from.y + spot.height / map.tilewidth; y++) {
      for (let x = from.x; x < from.x + spot.width / map.tilewidth; x++) rows[y][x] = ".";
    }
  }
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
    .map(tileOf);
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

  // The gate stands in the wall. Whoever leaves stands on the floor right below it.
  const [door] = markers.filter((m) => m.type === "exit_gate");
  if (!door) throw new Error(`${drawn}: no gate`);
  const sill = tileOf({ ...door, y: door.y + door.height });
  const gate = Array.from({ length: door.width / map.tilewidth }, (_, i) => ({
    x: sill.x + i,
    y: sill.y,
  }));
  gate.forEach((tile) => put(tile, "g"));

  // The edge has to be wall, and every spawn, stall and the gate has to be within reach of seat 1,
  // with a chest on every place for one and the Mintmaster asleep at his press: nothing walks
  // through either.
  const reached = new Set<string>();
  const queue = [heroes[0]];
  while (queue.length > 0) {
    const { x, y } = queue.pop()!;
    if (rows[y]?.[x] === undefined) throw new Error(`${drawn}: the edge is open at (${x}, ${y})`);
    if ("#cp".includes(rows[y][x]) || reached.has(`${x},${y}`)) continue;
    reached.add(`${x},${y}`);
    queue.push({ x: x + 1, y }, { x: x - 1, y }, { x, y: y + 1 }, { x, y: y - 1 });
  }
  const cutOff = [...heroes, ...slimes, ...stalls, merchant, ...gate].filter(
    (t) => !reached.has(`${t.x},${t.y}`),
  );
  if (cutOff.length > 0) throw new Error(`${drawn}: no way to ${JSON.stringify(cutOff)}`);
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
    throw new Error(`${drawn}: no way to the chests or the press at ${JSON.stringify(shutIn)}`);

  const text = rows.map((row) => row.join("")).join("\n") + "\n";
  writeFileSync(file(`../../programs/pawnished/maps/${drawn}.txt`), text);
  console.log(
    `${drawn}: ${width}x${height}, seats ${heroes.length}, slimes ${slimes.length}, stalls ${stalls.length}, chests ${chests.length}`,
  );
}
