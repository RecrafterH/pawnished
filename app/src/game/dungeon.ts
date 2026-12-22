import Phaser from "phaser";
import type { Drawn } from "../chain/lobbies";
import { compose, ROOM, type Lights, type Marker, type Tiled } from "./compose";
import { KIT } from "./kit";

/** One tile, in pixels of the art. */
export const TILE = 32;

/** The art is made for a screen this high and is only ever scaled in whole steps. */
const NATIVE_HEIGHT = 270;
/** A run is watched from closer on a large screen: there the hero is what matters, not the room. */
export const RUN_HEIGHT = 225;

/** Zooms a scene's camera in whole steps only, or the pixels turn to mush. */
export function fitCamera(scene: Phaser.Scene, native = NATIVE_HEIGHT): void {
  scene.cameras.main.setZoom(Math.max(2, Math.round(scene.scale.height / native)));
}

/** A dungeon is this much darker than its file says, so that the light of a torch shows on its floor. */
const DIM = 0.72;

/** The floor's depth. Everything standing on it goes by how far down it stands, and the light over all. */
const FLOOR_DEPTH = -1;
/** How a map file marks a tile as mirrored: the top bits of its number. */
const FLIPPED_X = 0x80000000;
const FLIPPED_Y = 0x40000000;
const TURNED = 0xe0000000;
/** The depth of the light, over everything else. */
export const LIGHT_DEPTH = 1_000_000;

/** The drawn map of the town above the dungeon. */
export const TOWN: Drawn = { name: "town", gate: 0 };
/** Markers that are drawn. The rest say where things happen. */
const STANDING = new Set(["prop", "landmark", "sign", "wall_decor", "bounty_board"]);
const STALL = "landmark:usurer_stall";
/** The Merchant's stall. He stands in it, wherever there is one. */
export const MERCHANT_STALL = "prop:stall_merchant";
/** The last frame of the gate's sheet: open, with its lamps lit. Frame 0 is shut, and it rises in between. */
export const GATE_LIT = 4;
/**
 * A map's gate stands against a north wall, in one of the places the map
 * is marked with for it. Each dungeon has its own sheet for it and a patch
 * of floor before it, named after its first tileset.
 */
const GATE = {
  frame: 96,
  offset: { x: -16, y: -32 },
  apron: { x: -16, y: 60 },
  of: (place: string) => ({ key: `gate.${place}`, file: `gates/${place}_north.png` }),
  apronOf: (place: string) => ({
    key: `gate_apron.${place}`,
    file: `gates/${place}_north_apron.png`,
  }),
};
/** What turns in the open gate: rings drawn inward, on the gate's own cell. */
const SWIRL = { key: "portal_swirl", file: "gates/portal_swirl_north.png", frames: 6, ms: 110 };
const LIGHT = { key: "light", file: "fx/light_torch.png", size: 128, reach: 1 };
/** The lights with a picture of their own, and how much farther than the map says each reaches. */
const LIGHTS: Record<string, typeof LIGHT> = {
  torch: { key: "light_torch", file: "fx/light_torch_large.png", size: 256, reach: 1.6 },
  candelabra: { key: "light_candle", file: "fx/light_candle.png", size: 160, reach: 1.2 },
  exit_gate: { key: "light_gate", file: "fx/light_gate_large.png", size: 320, reach: 1.8 },
};

type Tileset = {
  name: string;
  image: string;
  columns: number;
  tiles?: { id: number; type?: string; animation?: { tileid: number; duration: number }[] }[];
};
/**
 * In the wood no floor ends in a straight line. Where two kinds of ground
 * meet, the one grows into the other in tufts this deep at most, in steps
 * of two pixels like everything drawn here. A trodden path is always the
 * ground that gets grown over.
 */
const OVERGROWN = {
  place: "blackwood",
  layer: "floor_style",
  path: "floor_path",
  step: 2,
  deep: 4,
  /**
   * Where a path ends it has an edge of its own, ragged and clear beyond:
   * sixteen tiles in rows of four, tile n for a path that goes on to the
   * sides in n (1 up, 2 right, 4 down, 8 left).
   */
  edges: { key: "blackwood_path_edges", file: "tiles/blackwood_path_edges_32.png", columns: 4 },
};
/**
 * Every room of the wood has ground of its own, and in a doorway the two
 * met in a straight line. A doorway is trodden to a path instead, which
 * both rooms grow into. A doorway is a gap of at most this many tiles in
 * the trees along the edge of a room.
 */
const DOORWAY = 2;
/** The trees' crowns that hang over the ground beside them: kept off the path through a doorway. */
const HANGING = /^(edge|over_[NESW])$/;
/** A tile that changes its picture: where it is and the pictures it runs through. */
type Flicker = {
  tile: Phaser.Tilemaps.Tile;
  frames: { index: number; until: number }[];
  length: number;
};

const rgb = ([r, g, b]: number[], strength = 1) =>
  Phaser.Display.Color.GetColor(r * strength * 255, g * strength * 255, b * strength * 255);

/** Loads what `queue` asks for and resolves when it is all there. */
function load(scene: Phaser.Scene, queue: (loader: Phaser.Loader.LoaderPlugin) => void) {
  return new Promise<void>((resolve, reject) => {
    queue(scene.load);
    if (scene.load.list.size === 0) return resolve();
    const failed = (file: Phaser.Loader.File) => reject(new Error(`could not load ${file.url}`));
    scene.load.once(Phaser.Loader.Events.FILE_LOAD_ERROR, failed);
    scene.load.once(Phaser.Loader.Events.COMPLETE, () => {
      scene.load.off(Phaser.Loader.Events.FILE_LOAD_ERROR, failed);
      resolve();
    });
    scene.load.start();
  });
}

/** The picture of a prop, landmark or sign, which is named after its marker. */
function pictureOf({ name, width }: Marker): string {
  const [kind, what = kind] = name.split(":");
  return `props/${kind === "landmark" ? "landmark_" : ""}${what}_${width}.png`;
}

/**
 * A map as it was drawn, a dungeon or the town: the floor in its layers,
 * everything that stands on it, the gate, and the light of its torches over
 * all of it.
 */
export class Dungeon {
  readonly width: number;
  readonly height: number;
  /** The top left corner of each of the Usurer's stalls, in pixels. */
  readonly stalls: { x: number; y: number }[];
  /** Whether each tile is drawn as one nobody can stand on, row after row. */
  private readonly walls: boolean[];
  private readonly map: Phaser.Tilemaps.Tilemap;
  private readonly things: Phaser.GameObjects.GameObject[] = [];
  private gate?: Phaser.GameObjects.Image;
  private swirl?: Phaser.GameObjects.Sprite;
  private readonly flickers: Flicker[] = [];

  /** Loads a map and everything it is drawn with, then builds it with its gate in one of its places. */
  static async load(scene: Phaser.Scene, { name, gate: stands }: Drawn): Promise<Dungeon> {
    const { drawn, lights } = await Dungeon.drawn(scene, name, stands);
    const sets = drawn.tilesets.map(({ source }) => source.slice(source.lastIndexOf("/") + 1, -4));
    await load(scene, (loader) => {
      for (const set of sets) {
        if (!scene.cache.json.exists(set)) loader.json(set, `assets/tiles/${set}.tsj`);
      }
    });
    const tilesets: Tileset[] = sets.map((set) => scene.cache.json.get(set));
    const markers = drawn.layers.flatMap((layer) => layer.objects ?? []);
    await load(scene, (loader) => {
      const image = (key: string, file: string) => {
        if (!scene.textures.exists(key)) loader.image(key, `assets/${file}`);
      };
      tilesets.forEach((set) => image(set.name, `tiles/${set.image}`));
      markers.filter((m) => STANDING.has(m.type)).forEach((m) => image(pictureOf(m), pictureOf(m)));
      const [gate, apron] = [GATE.of(sets[0]), GATE.apronOf(sets[0])];
      image(apron.key, apron.file);
      if (sets[0] === OVERGROWN.place) image(OVERGROWN.edges.key, OVERGROWN.edges.file);
      for (const { key, file } of [LIGHT, ...Object.values(LIGHTS)]) image(key, file);
      for (const { key, file } of [gate, SWIRL]) {
        if (scene.textures.exists(key)) continue;
        loader.spritesheet(key, `assets/${file}`, {
          frameWidth: GATE.frame,
          frameHeight: GATE.frame,
        });
      }
    });
    // In the order the program's maps are built with: where it is drawn first.
    const gates = ["exit_gate", "exit_gate_candidate"].flatMap((type) =>
      markers.filter((marker) => marker.type === type),
    );
    // A map drawn by hand has the gate's light where the gate is drawn first.
    const lamp = ({ x, y, width, height }: Marker) => ({
      x: (x + width / 2) / TILE,
      y: (y + 0.6 * height) / TILE,
    });
    const [from, to] = [lamp(gates[0]), lamp(gates[stands])];
    const moved = lights.lights.map((light) =>
      Math.hypot(light.x - from.x, light.y - from.y) < 0.1 ? { ...light, ...to } : light,
    );
    const dim = name === TOWN.name ? 1 : DIM;
    const lit = { ...lights, ambient: lights.ambient * dim, lights: moved };
    return new Dungeon(scene, drawn, tilesets, markers, lit, sets[0], gates[stands]);
  }

  /**
   * A map and its lights: as it was drawn by hand, or put together from
   * the rooms of its dungeon.
   */
  private static async drawn(
    scene: Phaser.Scene,
    name: string,
    stands: number,
  ): Promise<{ drawn: Tiled; lights: Lights }> {
    const dungeon = Object.keys(KIT.dungeons).find((key) => KIT.dungeons[key].layouts[name]);
    const files = dungeon
      ? [`${dungeon}_rooms.tmj`, `${dungeon}_halls.tmj`]
      : [`${name}.tmj`, `${name}_lights.json`];
    await load(scene, (loader) => {
      for (const file of files) {
        if (!scene.cache.json.exists(file)) loader.json(file, `assets/maps/${file}`);
      }
    });
    const [first, second] = files.map((file) => scene.cache.json.get(file));
    if (!dungeon) return { drawn: first, lights: second };
    const { rooms, layouts } = KIT.dungeons[dungeon];
    const { frame, rooms: layout } = layouts[name];
    const sheets = { rooms: first, halls: second };
    return compose(dungeon, sheets, rooms, KIT.frames[frame], layout, stands);
  }

  private constructor(
    scene: Phaser.Scene,
    drawn: Tiled,
    tilesets: Tileset[],
    readonly markers: Marker[],
    lights: Lights,
    place: string,
    gate?: Marker,
  ) {
    this.width = drawn.width * TILE;
    this.height = drawn.height * TILE;
    const collision = drawn.layers.find((layer) => layer.name === "collision");
    this.walls = (collision?.data ?? []).map(Boolean);
    this.stalls = markers.filter((m) => m.name === STALL).map(({ x, y }) => ({ x, y }));

    const map = (this.map = scene.make.tilemap({
      tileWidth: TILE,
      tileHeight: TILE,
      width: drawn.width,
      height: drawn.height,
    }));
    const sheets = tilesets.map((set, i) =>
      map.addTilesetImage(set.name, set.name, TILE, TILE, 0, 0, drawn.tilesets[i].firstgid)!,
    );
    const animated = new Map<number, Flicker["frames"]>();
    tilesets.forEach((set, i) => {
      const first = drawn.tilesets[i].firstgid;
      for (const tile of set.tiles ?? []) {
        if (!tile.animation) continue;
        let until = 0;
        const frames = tile.animation.map(({ tileid, duration }) => ({
          index: first + tileid,
          until: (until += duration),
        }));
        animated.set(first + tile.id, frames);
      }
    });
    // What each tile is called, without the number of its variant.
    const kinds = new Map<number, string>();
    tilesets.forEach((set, i) => {
      for (const { id, type: called } of set.tiles ?? []) {
        if (called) kinds.set(drawn.tilesets[i].firstgid + id, called.replace(/_\d+$/, ""));
      }
    });

    // Only the wood has paths trodden through its doorways.
    const doorways = place === OVERGROWN.place ? this.doorways(drawn) : new Set<number>();
    for (const { name, type, data: laid } of drawn.layers) {
      // The collision layer is for the program, not for the eye.
      if (type !== "tilelayer" || name === "collision" || !laid?.some(Boolean)) continue;
      const wood = place === OVERGROWN.place && name === OVERGROWN.layer;
      const data = wood ? this.trodden(drawn, laid, kinds, doorways) : laid;
      const edges = wood ? this.edged(drawn, data, kinds) : undefined;
      const layer = map.createBlankLayer(name, sheets)!.setDepth(FLOOR_DEPTH);
      data.forEach((cell, at) => {
        if (cell === 0) return;
        // The top bits say which way the tile is turned.
        const gid = cell & ~TURNED;
        // The edge of a path is drawn over the ground with the tufts, not as a tile.
        if (edges?.has(at)) return;
        // Nor does a tree beside a doorway hang over the path through it.
        if (doorways.has(at) && name === "frames" && HANGING.test(kinds.get(gid) ?? "")) return;
        const tile = layer.putTileAt(gid, at % drawn.width, Math.floor(at / drawn.width))!;
        tile.flipX = (cell & FLIPPED_X) !== 0;
        tile.flipY = (cell & FLIPPED_Y) !== 0;
        const frames = animated.get(gid);
        if (frames) this.flickers.push({ tile, frames, length: frames[frames.length - 1].until });
      });
      if (edges) this.things.push(this.overgrow(scene, drawn, tilesets, data, kinds, edges));
    }

    for (const marker of markers) {
      if (STANDING.has(marker.type)) {
        // A marker is where a thing stands on the floor, and a picture higher
        // than that rises above it. Drawn in front of whoever stands further
        // up, behind whoever stands further down.
        const foot = marker.y + marker.height;
        const prop = scene.add.image(marker.x, foot, pictureOf(marker)).setOrigin(0, 1);
        this.things.push(prop.setDepth(foot));
      } else if (marker === gate) {
        const { offset, apron } = GATE;
        const decal = scene.add.image(
          marker.x + apron.x,
          marker.y + apron.y,
          GATE.apronOf(place).key,
        );
        const { key } = GATE.of(place);
        this.gate = scene.add.image(marker.x + offset.x, marker.y + offset.y, key, 0);
        if (!scene.anims.exists(SWIRL.key)) {
          scene.anims.create({
            key: SWIRL.key,
            frames: scene.anims.generateFrameNumbers(SWIRL.key),
            duration: SWIRL.frames * SWIRL.ms,
            repeat: -1,
          });
        }
        this.swirl = scene.add.sprite(this.gate.x, this.gate.y, SWIRL.key).play(SWIRL.key);
        // It stands by its foot, as the props do: whatever is beside the arch
        // is behind its stones, and a hero on the floor before it in front.
        // A hair past it, so that one level with its last row is behind too.
        const foot = marker.y + marker.height + 0.5;
        this.things.push(
          decal.setOrigin(0).setDepth(FLOOR_DEPTH),
          this.gate.setOrigin(0).setDepth(foot),
          this.swirl
            .setOrigin(0)
            .setDepth(foot + 0.5)
            .setVisible(false),
        );
      }
    }

    this.things.push(this.light(scene, lights));
  }

  /**
   * The light of the room as one picture, laid over everything: the dim of
   * the dungeon, brightened and coloured around each torch.
   */
  private light(scene: Phaser.Scene, { ambient, ambient_color, lights }: Lights) {
    const shade = scene.add.renderTexture(0, 0, this.width, this.height).setOrigin(0);
    shade.fill(rgb(ambient_color, ambient));
    for (const { kind, x, y, r, color, k } of lights) {
      const { key, size, reach } = LIGHTS[kind ?? ""] ?? LIGHT;
      shade.stamp(key, undefined, x * TILE, y * TILE, {
        scale: (2 * r * reach * TILE) / size,
        tint: rgb(color),
        alpha: Math.min(1, k),
        blendMode: Phaser.BlendModes.ADD,
      });
    }
    shade.render();
    return shade.setBlendMode(Phaser.BlendModes.MULTIPLY).setDepth(LIGHT_DEPTH);
  }

  /**
   * Whether a tile is drawn as wall, or lies outside the map. A run asks the
   * program's own floor instead: this is for the town, which has none.
   */
  isWall(x: number, y: number): boolean {
    const inside = x >= 0 && y >= 0 && x < this.width / TILE && y < this.height / TILE;
    return !inside || this.walls[y * (this.width / TILE) + x];
  }

  /** Light breaks out of the gate, over whoever steps through it. */
  flare(key: string): void {
    if (!this.gate) return;
    const light = this.gate.scene.add.sprite(this.gate.x, this.gate.y, key).setOrigin(0);
    light.setBlendMode(Phaser.BlendModes.ADD).setDepth(LIGHT_DEPTH).play(key);
    light.once(Phaser.Animations.Events.ANIMATION_COMPLETE, () => light.destroy());
  }

  /** Shows the gate at one frame of its sheet: 0 is shut, `GATE_LIT` open. */
  showGate(frame: number): void {
    this.gate?.setFrame(frame);
    this.swirl?.setVisible(frame === GATE_LIT);
  }

  /** Moves the animated tiles on. */
  update(time: number): void {
    for (const { tile, frames, length } of this.flickers) {
      const at = time % length;
      tile.index = frames.find((frame) => at < frame.until)!.index;
    }
  }

  /** The ground of a map with a path laid through every doorway between two rooms. */
  private trodden(
    drawn: Tiled,
    ground: number[],
    kinds: Map<number, string>,
    doorways: Set<number>,
  ): number[] {
    const paths = [...kinds].filter(([, kind]) => kind === OVERGROWN.path).map(([gid]) => gid);
    if (paths.length === 0) return ground;
    const across = (at: number) => (at % drawn.width) + Math.floor(at / drawn.width);
    return ground.map((cell, at) => (doorways.has(at) ? paths[across(at) % paths.length] : cell));
  }

  /** The tiles of the gaps in the trees along the edges of the rooms, through which a path is trodden. */
  private doorways(drawn: Tiled): Set<number> {
    const wide = DOORWAY;
    const wall = (x: number, y: number) =>
      x < 0 || y < 0 || x >= drawn.width || y >= drawn.height || this.walls[y * drawn.width + x];
    /** Whether a tile is on the edge of its room. */
    const edge = (at: number) => at % ROOM === 0 || at % ROOM === ROOM - 1;
    /** How wide the gap in the wall is that a tile stands in, along one line. */
    const gap = (x: number, y: number, dx: number, dy: number) => {
      let [back, on] = [1, 1];
      while (back <= wide && !wall(x - back * dx, y - back * dy)) back++;
      while (on <= wide && !wall(x + on * dx, y + on * dy)) on++;
      return back + on - 1;
    };
    const doorways = new Set<number>();
    for (let y = 0; y < drawn.height; y++) {
      for (let x = 0; x < drawn.width; x++) {
        const doorway =
          !wall(x, y) &&
          ((edge(x) && gap(x, y, 0, 1) <= wide) || (edge(y) && gap(x, y, 1, 0) <= wide));
        if (doorway) doorways.add(y * drawn.width + x);
      }
    }
    return doorways;
  }

  /**
   * The tiles of a path that it ends at, and for each the sides it goes on
   * to. A wall counts as more path: a path ends on open ground only.
   */
  private edged(drawn: Tiled, ground: number[], kinds: Map<number, string>): Map<number, number> {
    const path = (x: number, y: number) =>
      x < 0 ||
      y < 0 ||
      x >= drawn.width ||
      y >= drawn.height ||
      this.walls[y * drawn.width + x] ||
      kinds.get(ground[y * drawn.width + x] & ~TURNED) === OVERGROWN.path;
    const edges = new Map<number, number>();
    ground.forEach((cell, at) => {
      const [x, y] = [at % drawn.width, Math.floor(at / drawn.width)];
      if (this.walls[at] || kinds.get(cell & ~TURNED) !== OVERGROWN.path) return;
      const sides =
        Number(path(x, y - 1)) |
        (Number(path(x + 1, y)) << 1) |
        (Number(path(x, y + 1)) << 2) |
        (Number(path(x - 1, y)) << 3);
      if (sides !== 15) edges.set(at, sides);
    });
    return edges;
  }

  /**
   * Draws the edges of the paths, and the tufts where two other kinds of
   * ground meet, over the layer they are on: a picture as large as the map,
   * made once.
   */
  private overgrow(
    scene: Phaser.Scene,
    drawn: Tiled,
    tilesets: Tileset[],
    ground: number[],
    kinds: Map<number, string>,
    edges: Map<number, number>,
  ): Phaser.GameObjects.Image {
    const key = "overgrown";
    if (scene.textures.exists(key)) scene.textures.remove(key);
    const canvas = scene.textures.createCanvas(key, this.width, this.height)!;
    const pen = canvas.getContext();
    const { step, deep, path } = OVERGROWN;
    /** Where a tile is on its sheet. */
    const cut = (gid: number) => {
      let i = drawn.tilesets.length - 1;
      while (drawn.tilesets[i].firstgid > gid) i--;
      const at = gid - drawn.tilesets[i].firstgid;
      const { name, columns } = tilesets[i];
      const sheet = scene.textures.get(name).getSourceImage() as CanvasImageSource;
      return { sheet, x: (at % columns) * TILE, y: Math.floor(at / columns) * TILE };
    };
    const floor = (x: number, y: number) =>
      x >= 0 && y >= 0 && x < drawn.width && y < drawn.height && !this.walls[y * drawn.width + x]
        ? ground[y * drawn.width + x] & ~TURNED
        : 0;
    for (let y = 0; y < drawn.height; y++) {
      for (let x = 0; x < drawn.width; x++) {
        const here = floor(x, y);
        if (!here) continue;
        for (const [dx, dy] of [
          [1, 0],
          [0, 1],
        ]) {
          const there = floor(x + dx, y + dy);
          if (!there || kinds.get(here) === kinds.get(there)) continue;
          // The path is grown over, whichever side of the edge it is on.
          const inward = kinds.get(here) === path;
          // Unless it has an edge of its own there.
          const pathAt = inward ? y * drawn.width + x : (y + dy) * drawn.width + x + dx;
          if ((inward || kinds.get(there) === path) && edges.has(pathAt)) continue;
          const from = inward ? there : here;
          const [tx, ty] = inward ? [x, y] : [x + dx, y + dy];
          const { sheet, x: sx, y: sy } = cut(from);
          for (let along = 0; along < TILE; along += step) {
            // The same edge always grows the same tufts.
            const dice = Math.imul(
              (x * 73856093) ^ (y * 19349663) ^ (along * 83492791) ^ dx,
              2654435761,
            );
            const depth = step * ((dice >>> 16) % (deep + 1));
            if (depth === 0) continue;
            // The strip of the tile grown into that lies against the edge.
            const far = inward ? TILE - depth : 0;
            const [lx, ly, w, h] = dx ? [far, along, depth, step] : [along, far, step, depth];
            pen.drawImage(sheet, sx + lx, sy + ly, w, h, tx * TILE + lx, ty * TILE + ly, w, h);
          }
        }
      }
    }
    const { key: sheet, columns } = OVERGROWN.edges;
    const cuts = scene.textures.get(sheet).getSourceImage() as CanvasImageSource;
    const around = [
      [0, -1],
      [1, 0],
      [0, 1],
      [-1, 0],
    ];
    for (const [at, sides] of edges) {
      const [tx, ty] = [at % drawn.width, Math.floor(at / drawn.width)];
      const [x, y] = [tx * TILE, ty * TILE];
      // Beyond its edge lies the ground the path ends on: that of the first side it does not go on to.
      const beyond = around
        .filter((_, side) => !(sides & (1 << side)))
        .map(([dx, dy]) => floor(tx + dx, ty + dy))
        .find((gid) => gid && kinds.get(gid) !== path);
      if (beyond) {
        const { sheet: from, x: fx, y: fy } = cut(beyond);
        pen.drawImage(from, fx, fy, TILE, TILE, x, y, TILE, TILE);
      }
      const [sx, sy] = [(sides % columns) * TILE, Math.floor(sides / columns) * TILE];
      pen.drawImage(cuts, sx, sy, TILE, TILE, x, y, TILE, TILE);
    }
    canvas.refresh();
    return scene.add.image(0, 0, key).setOrigin(0).setDepth(FLOOR_DEPTH);
  }

  destroy(): void {
    this.things.forEach((thing) => thing.destroy());
    this.map.destroy();
  }
}
