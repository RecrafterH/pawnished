// Puts a map together from a dungeon's drawn rooms. A frame says how many
// rooms a map has and where; a layout names the room in each of its places.
// The rooms are copied out of the dungeon's two sheets, the doors between
// them opened and every other door shut, and then the things no room has of
// its own are put in: where the heroes come down, the Usurer's stalls, the
// Merchant's, and the places the gate may stand. The map builder charts the
// program's maps from the result, and the page draws it.

/** The side of a room, in tiles. A hall is two of them wide and high. */
export const ROOM = 16;
const TILE = 32;

export type Marker = {
  name: string;
  type: string;
  x: number;
  y: number;
  width: number;
  height: number;
  properties?: { name: string; value: unknown }[];
};
export type Layer = { name: string; type: string; data?: number[]; objects?: Marker[] };
export type Tiled = {
  width: number;
  height: number;
  tilesets: { firstgid: number; source: string }[];
  layers: Layer[];
};
/** `kind` names what gives the light: a torch, a candelabra, the gate. */
export type Light = { kind?: string; x: number; y: number; r: number; color: number[]; k: number };
export type Lights = { ambient: number; ambient_color: number[]; lights: Light[] };

type Place = [x: number, y: number];
/** A drawn room: where it is on its sheet, and what the drawing cannot say. */
export type Room = {
  at: Place;
  /** Drawn on the sheet of halls and small rooms. */
  hall?: true;
  /** How many places of a frame it fills, when more than one. */
  size?: Place;
  /** Its walls with every door open, a bit per tile, row after row. */
  doors: string;
  /** Where two heroes come down in it, and the corners of its alcoves. */
  spawns: Place[];
  alcoves: Place[];
};
export type Frame = {
  grid: Place;
  /** The places rooms go in, in the order a layout names them. */
  slots: Place[];
  /** The places whose rooms the heroes come down in. */
  spawns: Place[];
  /** The places whose rooms have a spot for the gate. Twice the same: two spots in one room. */
  gates: Place[];
  /** How many stalls the Usurer has. */
  stalls: number;
};
export type Sheets = { rooms: Tiled; halls: Tiled };

/** What hangs on a wall. */
const HUNG = new Set(["wall_decor", "sign"]);
/** What the sign of a themed room is called. */
const SIGN = "prop:sign_";
/** The markers of a room that say what one tile is for. */
const POINTS = new Set(["monster_spawn", "chest", "boss_spawn", "kickable", "interact"]);
/** The spots a gate may take against a room's north wall: the doorway first, then beside it. */
const GATE_SPOTS = [7, 11, 3, 12, 2, 10, 4];
/** Two gates in one room stand to either side of it, so neither corner is nearer to one. */
const PAIRED_SPOTS = [3, 11, 2, 12, 4, 10];

type Glow = [r: number, color: number[], k: number];
const WARM = [1, 0.66, 0.34];
const CANDLE = [1, 0.86, 0.62];
const LAVA = [1, 0.45, 0.16];
const MOLTEN = [1, 0.7, 0.3];
/** The light a thing gives, by the name of its marker. */
const GLOWS: Record<string, Glow> = {
  exit_gate: [3.4, [0.31, 0.65, 0.6], 0.7],
  "landmark:usurer_stall": [2.4, [0.56, 0.36, 0.85], 0.5],
  "prop:stall_merchant": [2.6, CANDLE, 0.55],
  "prop:candelabra": [2.6, CANDLE, 0.7],
  "prop:brazier": [4.2, WARM, 0.95],
  "prop:crucible": [3.6, [1, 0.78, 0.3], 0.85],
  "prop:slime_nest": [2.2, [1, 0.86, 0.4], 0.5],
  "prop:glowcap": [1.8, [0.5, 0.9, 0.8], 0.5],
  "prop:lantern": [3.2, CANDLE, 0.8],
  "prop:campfire_small": [3.8, WARM, 0.9],
  "prop:censer": [2.6, [0.95, 0.9, 0.55], 0.7],
  "landmark:coin_press": [3.2, CANDLE, 0.35],
  "landmark:furnace": [5.5, LAVA, 1],
  "landmark:campfire": [5, WARM, 1],
  "landmark:moon_pool": [4.2, [0.62, 0.72, 1], 0.8],
  "landmark:treasure_vault": [2.4, LAVA, 0.5],
  "landmark:shrine": [3, [0.4, 0.9, 0.8], 0.6],
  "landmark:skull_pile": [2.2, CANDLE, 0.45],
  "landmark:chapel_altar": [3.4, [0.95, 0.9, 0.6], 0.7],
};
/** The torch in a wall, by its number in every dungeon's tiles. */
const TORCH = 10;
/**
 * How each dungeon is lit: how dark it is and in what colour, how far its
 * torches reach, what glows in its hazard layer, and whether the moon
 * shines into its rooms.
 */
const MOODS: Record<
  string,
  { ambient: number; colour: number[]; torch: Glow; glowing: Record<number, number[]>; moon?: Glow }
> = {
  old_mint: {
    ambient: 0.66,
    colour: [1, 0.93, 0.84],
    torch: [4.6, WARM, 1.05],
    glowing: { 17: LAVA, 290: MOLTEN, 292: MOLTEN },
  },
  // A wood at night, but one the hero can still find their way through.
  blackwood: {
    ambient: 0.7,
    colour: [0.96, 1, 0.97],
    torch: [4, WARM, 0.95],
    glowing: {},
    moon: [7, [0.8, 0.9, 0.76], 0.62],
  },
  // Its stone and gold are dark in themselves: it takes more light to read.
  dragons_hoard: {
    ambient: 0.74,
    colour: [1, 0.97, 0.92],
    torch: [4.2, WARM, 1],
    glowing: { 15: LAVA, 17: LAVA, 296: MOLTEN },
  },
};

const sizeOf = (room: Room): Place => room.size ?? [1, 1];
const bit = (hex: string, i: number) =>
  (parseInt(hex.slice(2 * (i >> 3), 2 * (i >> 3) + 2), 16) >> (i % 8)) & 1;

/**
 * A door in the edge of a room: its two tiles, the four its frame is drawn
 * on, a tile of plain wall on the same side, where the sign of a themed
 * room hangs beside it, and the step that leads out.
 */
type Door = { tiles: Place[]; frame: Place[]; plain: Place; sign: Place; out: Place };

/** The doors of a room: one in the middle of every side of every place it fills. */
function doorsOf([across, down]: Place): Door[] {
  const [wide, high] = [across * ROOM, down * ROOM];
  const doors: Door[] = [];
  for (let i = 0; i < across; i++) {
    for (const [y, step] of [
      [0, -1],
      [high - 1, 1],
    ]) {
      const along = (x: number): Place => [i * ROOM + x, y];
      doors.push({
        tiles: [7, 8].map(along),
        frame: [6, 7, 8, 9].map(along),
        plain: along(4),
        sign: along(10),
        out: [0, step],
      });
    }
  }
  for (let i = 0; i < down; i++) {
    for (const [x, step] of [
      [0, -1],
      [wide - 1, 1],
    ]) {
      const along = (y: number): Place => [x, i * ROOM + y];
      doors.push({
        tiles: [7, 8].map(along),
        frame: [6, 7, 8, 9].map(along),
        plain: along(4),
        sign: along(6),
        out: [step, 0],
      });
    }
  }
  return doors;
}

/**
 * The map of one layout: the rooms named in `layout`, in the places of
 * `frame`, drawn with the sheets of `dungeon`, and lit. `stands` is the
 * place the gate has in this run, for its light.
 */
export function compose(
  dungeon: string,
  sheets: Sheets,
  rooms: Record<string, Room>,
  frame: Frame,
  layout: string[],
  stands = 0,
): { drawn: Tiled; lights: Lights } {
  const [width, height] = [frame.grid[0] * ROOM, frame.grid[1] * ROOM];
  const at = (x: number, y: number) => y * width + x;
  const inside = (x: number, y: number) => x >= 0 && y >= 0 && x < width && y < height;
  const layers: Layer[] = sheets.rooms.layers.map((layer) =>
    layer.data
      ? { ...layer, width, height, data: new Array<number>(width * height).fill(0) }
      : { ...layer, objects: [] },
  );
  const markers = layers.find((layer) => layer.objects)!.objects!;
  // Where no room is, nobody walks.
  const walls = new Array<boolean>(width * height).fill(true);
  const placed = layout.map((name, i) => {
    const [room, [sx, sy]] = [rooms[name], frame.slots[i]];
    const sheet = room.hall ? sheets.halls : sheets.rooms;
    const [wide, high] = sizeOf(room).map((n) => n * ROOM);
    const from = { x: room.at[0] * ROOM, y: room.at[1] * ROOM };
    const to = { x: sx * ROOM, y: sy * ROOM };
    return { room, sheet, wide, high, from, to, slot: i };
  });

  // The rooms as they are drawn, each with all its doors open.
  for (const { room, sheet, wide, high, from, to } of placed) {
    const drawnWalls = sheet.layers.find((layer) => layer.name === "collision")!.data!;
    for (const layer of sheet.layers) {
      const into = layers.find((mine) => mine.name === layer.name);
      if (!into) continue;
      for (const marker of layer.objects ?? []) {
        const [x, y] = [marker.x / TILE - from.x, marker.y / TILE - from.y];
        if (x < 0 || y < 0 || x >= wide || y >= high) continue;
        into.objects!.push({ ...marker, x: (to.x + x) * TILE, y: (to.y + y) * TILE });
      }
      if (!layer.data) continue;
      for (let y = 0; y < high; y++) {
        for (let x = 0; x < wide; x++) {
          into.data![at(to.x + x, to.y + y)] = layer.data[(from.y + y) * sheet.width + from.x + x];
        }
      }
    }
    for (let y = 0; y < high; y++) {
      for (let x = 0; x < wide; x++) {
        walls[at(to.x + x, to.y + y)] = !!drawnWalls[(from.y + y) * sheet.width + from.x + x];
      }
    }
    for (const [x, y] of doorsOf(sizeOf(room)).flatMap((door) => door.tiles)) {
      walls[at(to.x + x, to.y + y)] = !!bit(room.doors, y * wide + x);
    }
  }

  // A door stays open only where the room behind it has one too. Where the
  // drawing has it otherwise, a shut door is drawn over with the plain wall
  // of its side, and an open one with the floor just inside.
  const open = walls.map((wall) => !wall);
  const shut = new Set<number>();
  for (const { room, sheet, from, to } of placed) {
    const drawnAs = (layer: Layer, [x, y]: Place) =>
      layer.data![(from.y + y) * sheet.width + from.x + x];
    const drawnWalls = sheet.layers.find((layer) => layer.name === "collision")!;
    for (const {
      tiles: doorway,
      frame: posts,
      plain,
      sign,
      out: [dx, dy],
    } of doorsOf(sizeOf(room))) {
      const through = doorway.every(([x, y]) => {
        const [bx, by] = [to.x + x + dx, to.y + y + dy];
        return open[at(to.x + x, to.y + y)] && inside(bx, by) && open[at(bx, by)];
      });
      for (const [x, y] of doorway) walls[at(to.x + x, to.y + y)] = !through;
      if (!through) shut.add(at(to.x + sign[0], to.y + sign[1]));
      const drawnShut = !!drawnAs(drawnWalls, doorway[0]);
      if (through !== drawnShut) continue;
      for (const layer of sheet.layers) {
        const into = layers.find((mine) => mine.name === layer.name)?.data;
        if (!layer.data || !into || layer.name === "collision") continue;
        const put = ([x, y]: Place, gid: number) => (into[at(to.x + x, to.y + y)] = gid);
        if (through) {
          for (const [x, y] of doorway) put([x, y], drawnAs(layer, [x - dx, y - dy]));
          continue;
        }
        for (const [x, y] of posts) {
          put([x, y], drawnAs(layer, plain));
          // A frame's posts reach two tiles into the room.
          if (layer.name !== "frames") continue;
          put([x - dx, y - dy], 0);
          put([x - 2 * dx, y - 2 * dy], 0);
        }
      }
    }
  }

  // The sign of a themed room hangs by each of its doors, and goes with a door that is shut.
  const hangs = ({ name, x, y }: Marker) =>
    name.startsWith(SIGN) && shut.has(at(Math.floor(x / TILE), Math.floor(y / TILE)));
  markers.splice(0, markers.length, ...markers.filter((marker) => !hangs(marker)));

  // Nothing new is put where a monster waits, a chest stands or something can be used.
  const taken = new Set(
    markers
      .filter(({ type }) => POINTS.has(type))
      .map(({ x, y }) => at(Math.floor(x / TILE), Math.floor(y / TILE))),
  );
  const free = (x: number, y: number) => inside(x, y) && !walls[at(x, y)] && !taken.has(at(x, y));
  const mark = (type: string, name: string, x: number, y: number, size = 1) => {
    markers.push({ name, type, x: x * TILE, y: y * TILE, width: size * TILE, height: size * TILE });
    for (let i = 0; i < size * size; i++) taken.add(at(x + (i % size), y + Math.floor(i / size)));
  };
  const comesDown = (slot: number) =>
    frame.spawns.some(([x, y]) => x === frame.slots[slot][0] && y === frame.slots[slot][1]);

  for (const { room, to, slot } of placed) {
    if (!comesDown(slot)) continue;
    for (const [x, y] of room.spawns) {
      if (free(to.x + x, to.y + y)) mark("player_spawn", "player_spawn", to.x + x, to.y + y);
    }
  }

  // The Usurer has a stall in an alcove of the rooms the heroes come down
  // in, and the Merchant in one of another room if there is one.
  const alcovesOf = (down: boolean) =>
    placed
      .filter(({ slot }) => comesDown(slot) === down)
      .flatMap(({ room, to }) =>
        room.alcoves.slice(0, down ? 1 : undefined).map(([x, y]): Place => [to.x + x, to.y + y]),
      );
  const [near, far] = [alcovesOf(true), alcovesOf(false)];
  const merchant = far[0] ?? near.pop();
  const stall = (type: string, name: string, [x, y]: Place) => {
    mark(name.split(":")[0], name, x, y, 2);
    for (const tile of [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)]) walls[tile] = true;
    mark(type, type, x, y + 2);
  };
  for (const alcove of near.slice(0, frame.stalls))
    stall("usurer_stall", "landmark:usurer_stall", alcove);
  if (merchant) stall("merchant", "prop:stall_merchant", merchant);

  // The gate stands two tiles deep against a north wall, with the floor
  // in front of it free.
  const gates: Place[] = [];
  const gateAt = ([sx, sy]: Place, spot: number): Place | undefined => {
    const [x, y] = [sx * ROOM + spot, sy * ROOM + 1];
    const wall = [-1, 0, 1, 2].every((step) => walls[at(x + step, y - 1)]);
    const clear = [0, 1, 2].every((row) => free(x, y + row) && free(x + 1, y + row));
    return wall && clear ? [x, y] : undefined;
  };
  frame.gates.forEach((slot, i) => {
    const shared = frame.gates.filter(([x, y]) => x === slot[0] && y === slot[1]).length > 1;
    const gate = (shared ? PAIRED_SPOTS : GATE_SPOTS)
      .map((spot) => gateAt(slot, spot))
      .find(Boolean);
    if (!gate) throw new Error(`no place for gate ${i + 1}`);
    gates.push(gate);
    mark(i === 0 ? "exit_gate" : "exit_gate_candidate", "exit_gate", gate[0], gate[1], 2);
  });

  // Nothing hangs on the wall where the gate stands in this run.
  const [gx, gy] = gates[stands];
  const behind = ({ type, x, y }: Marker) =>
    HUNG.has(type) && Math.abs(x / TILE - gx - 0.5) < 2 && y / TILE < gy + 1;
  markers.splice(0, markers.length, ...markers.filter((marker) => !behind(marker)));

  layers.find((layer) => layer.name === "collision")!.data = walls.map(Number);
  const drawn = { ...sheets.rooms, width, height, layers };
  return { drawn, lights: light(dungeon, drawn, gates[stands]) };
}

/** Lights a map: its torches, what glows on it, its themed rooms and its gate. */
function light(dungeon: string, { width, layers }: Tiled, gate: Place): Lights {
  const mood = MOODS[dungeon];
  const lights: Light[] = [];
  const shine = (x: number, y: number, [r, color, k]: Glow) => lights.push({ x, y, r, color, k });
  const data = (name: string) => layers.find((layer) => layer.name === name)?.data ?? [];
  data("ground").forEach((gid, i) => {
    if (gid === TORCH) shine((i % width) + 0.5, Math.floor(i / width) + 1.1, mood.torch);
  });
  data("hazard").forEach((gid, i) => {
    const [x, y] = [i % width, Math.floor(i / width)];
    // One light for every other tile is as bright as the drawn maps are.
    if (mood.glowing[gid] && (x + y) % 2 === 0)
      shine(x + 0.5, y + 0.5, [2.2, mood.glowing[gid], 0.55]);
  });
  const markers = layers.flatMap((layer) => layer.objects ?? []);
  const roomOf = ({ x, y }: Marker) =>
    `${Math.floor(x / TILE / ROOM)},${Math.floor(y / TILE / ROOM)}`;
  // A themed room is washed in its colour, which also falls out of its doors.
  const themes = new Map<string, number[]>();
  for (const marker of markers.filter(({ type }) => type === "theme_light")) {
    const hex = String(marker.properties?.find(({ name }) => name === "color")?.value ?? "");
    const colour = [1, 3, 5].map((from) => parseInt(hex.slice(from, from + 2), 16) / 255);
    themes.set(roomOf(marker), colour);
    shine((marker.x + marker.width / 2) / TILE, (marker.y + marker.height / 2) / TILE, [
      7.5,
      colour,
      0.26,
    ]);
  }
  for (const marker of markers) {
    const { name, x, y, width: wide, height: high } = marker;
    const here = (glow: Glow) => shine((x + wide / 2) / TILE, (y + 0.6 * high) / TILE, glow);
    const theme = themes.get(roomOf(marker));
    if (name.startsWith(SIGN) && theme) shine(x / TILE + 0.5, y / TILE + 0.5, [3.4, theme, 0.75]);
    else if (name !== "exit_gate" && GLOWS[name]) here(GLOWS[name]);
  }
  shine(gate[0] + 1, gate[1] + 1.2, GLOWS.exit_gate);
  if (mood.moon) {
    const rooms = new Set(markers.map(roomOf));
    for (const room of rooms) {
      const [x, y] = room.split(",").map(Number);
      shine((x + 0.5) * ROOM, (y + 0.5) * ROOM, mood.moon);
    }
  }
  return { ambient: mood.ambient, ambient_color: mood.colour, lights };
}
