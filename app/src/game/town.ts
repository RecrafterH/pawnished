import Phaser from "phaser";
import type { Session } from "../chain/session";
import { Direction, SLOTS_PER_SECOND, STEP_SLOTS } from "../generated";
import { animateActors, Bystander, HeroActor, loadActors } from "./actors";
import { loadBoard, PriceBoard } from "./board";
import { Dungeon, fitCamera, GATE_LIT, MERCHANT_STALL, TILE, TOWN } from "./dungeon";
import { ahead } from "./floor";
import { animateRun, loadRun } from "./play";
import { loadPointers, Pointer, POINTS } from "./pointer";
import { animateUsurer, loadUsurer, Usurer } from "./usurer";
import { loadWalking, Walking } from "./walking";

/** A place in town where something can be done. */
export type Station = "gate" | "usurer" | "merchant";

/**
 * The markers of the drawn town that make a station. A marker on the floor
 * makes one of its own tile. The gate and a stall stand on theirs, so their
 * station is the floor from this many rows below the marker's top, all
 * across its width: the whole apron of the gate, the whole front of a stall.
 * Such a floor is the station and no step more; a single tile also counts
 * from the tiles next to it.
 */
const STATIONS: Record<string, { station: Station; below?: number }> = {
  exit_gate: { station: "gate", below: 1 },
  "npc:tollkeeper": { station: "gate" },
  usurer_stall: { station: "usurer" },
  "landmark:usurer_stall": { station: "usurer", below: 2 },
  [MERCHANT_STALL]: { station: "merchant", below: 1 },
};
/**
 * The name plates that hang in the square: the marker each hangs over, and
 * how far above it, in pixels of the map. The Usurer needs none: he stands
 * taller than his stall, and a plate would hang in his face.
 */
const PLATES: Record<string, { plate: string; above: number }> = {
  [MERCHANT_STALL]: { plate: "merchant", above: 24 },
  "npc:tollkeeper": { plate: "tollkeeper", above: 20 },
};
/** Over everything that stands in the square. */
const PLATE_DEPTH = 900_000;
/** How the stalls of the townsfolk are named, each after who keeps it. */
const STALL = "prop:stall_";
/** The price board stands at the square's right edge: the tile its posts end on. */
const BOARD_AT = { x: 12, y: 5 };
/** The Usurer stands taller than the wall behind him: the camera leaves this much above the square. */
const HEADROOM = 32;
const STEP_MS = (Number(STEP_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);
/** About the height of the card and the panels the page lays over the foot of the screen, in its pixels. */
const FOOT = 230;
const MUSIC = { key: "music_town_loop", volume: 0.3, fadeMs: 1500 };

/**
 * The square above the dungeon, where the player is between runs. Nothing
 * here is on chain: the hero only walks from one station to the next, and
 * the page shows what can be done at the one they stand at. Being the first
 * scene, it also loads what the run needs.
 */
export class Town extends Phaser.Scene {
  /** The station the hero stands at. */
  station?: Station;
  /** Whether the square is drawn and the hero can walk. */
  ready = false;
  private square?: Dungeon;
  private hero?: HeroActor;
  private usurers: Usurer[] = [];
  private keepers: Bystander[] = [];
  private board?: PriceBoard;
  /** An arrow to the Merchant and one to the gate, each with the place it points at. */
  private ways: { pointer: Pointer; to: { x: number; y: number } }[] = [];
  private stations: { station: Station; x: number; y: number; reach: number }[] = [];
  /** The tiles the townsfolk and the counters of the stalls stand on. */
  private taken: { x: number; y: number }[] = [];
  private tile = { x: 0, y: 0 };
  private facing = Direction.Down;
  private readyAt = 0;
  private walking?: Walking;
  private music?: Phaser.Sound.BaseSound;

  constructor(private readonly session: Session) {
    super("town");
  }

  preload(): void {
    loadActors(this.load);
    loadUsurer(this.load);
    loadWalking(this.load);
    loadRun(this.load);
    loadBoard(this.load);
    loadPointers(this.load);
    this.load.audio(MUSIC.key, `assets/sound/${MUSIC.key}.ogg`);
    for (const { plate } of Object.values(PLATES)) {
      this.load.image(`plate_${plate}`, `assets/ui/stall_plate_${plate}.png`);
    }
  }

  create(): void {
    animateActors(this.anims);
    animateUsurer(this.anims);
    animateRun(this.anims);
    this.walking = new Walking(this);
    this.music = this.sound.add(MUSIC.key, { loop: true });
    this.events.on(Phaser.Scenes.Events.WAKE, this.strikeUp, this);
    this.events.on(Phaser.Scenes.Events.WAKE, this.browse, this);
    this.events.on(Phaser.Scenes.Events.SLEEP, () => this.music!.stop());
    this.strikeUp();

    this.cameras.main.setRoundPixels(true);
    this.scale.on(Phaser.Scale.Events.RESIZE, this.frame, this);
    Dungeon.load(this, TOWN).then(
      (square) => this.build(square),
      (error) => console.error(error),
    );
  }

  /**
   * Fades the music of the town in. A browser plays nothing before the first
   * key or click, and that may come when the player is already down below.
   */
  private strikeUp(): void {
    if (this.scene.isSleeping()) return;
    if (this.sound.locked) {
      return void this.sound.once(Phaser.Sound.Events.UNLOCKED, this.strikeUp, this);
    }
    const music = this.music!;
    this.tweens.killTweensOf(music);
    music.play({ volume: 0 });
    this.tweens.add({ targets: music, volume: MUSIC.volume, duration: MUSIC.fadeMs });
  }

  /** Looks at the Pawn Exchange for the price board. A look that fails leaves the board as it is. */
  private browse(): void {
    this.session.browse().catch((error) => console.error(error));
  }

  /** Peoples the square once it is drawn, and puts the hero where they come up. */
  private build(square: Dungeon): void {
    this.square = square;
    square.showGate(GATE_LIT);
    this.usurers = square.stalls.map((stall) => new Usurer(this, stall));
    for (const marker of square.markers) {
      const { name, type, x, y, width, height } = marker;
      const tile = { x: x / TILE, y: y / TILE };
      const [, sheet] = name.split(":");
      // Only those of the townsfolk the game has a sheet for are in the square:
      // behind the counter of their stall if they have one, or where they were drawn.
      if (type === "npc" && this.textures.exists(sheet)) {
        const shop = square.markers.find((other) => other.name === STALL + sheet);
        if (shop) this.keepers.push(Bystander.inShop(this, sheet, shop));
        else {
          new Bystander(this, sheet, tile.x, tile.y);
          this.taken.push(tile);
        }
      }
      // A stall's counter is wall on the map. Nobody walks in behind it either.
      if (name.startsWith(STALL)) {
        for (let i = 0; i < width / TILE; i++) this.taken.push({ x: tile.x + i, y: tile.y - 1 });
      }
      const centre = { x: x + width / 2, y: y + height / 2 };
      if (name === MERCHANT_STALL) {
        this.ways.push({ pointer: new Pointer(this, POINTS.merchant), to: centre });
      }
      if (type === "exit_gate") {
        this.ways.push({ pointer: new Pointer(this, POINTS.gate), to: centre });
      }
      const hung = PLATES[name];
      if (hung) {
        const plate = this.add.image(x + width / 2, y - hung.above, `plate_${hung.plate}`);
        plate.setOrigin(0.5, 1).setDepth(PLATE_DEPTH);
      }
      if (type === "player_spawn") this.tile = tile;
      const at = STATIONS[name];
      if (at?.below) {
        const rows = Math.max(1, height / TILE - at.below);
        for (let i = 0; i < width / TILE; i++) {
          for (let j = 0; j < rows; j++) {
            const [sx, sy] = [tile.x + i, tile.y + at.below + j];
            this.stations.push({ station: at.station, x: sx, y: sy, reach: 0 });
          }
        }
      } else if (at) this.stations.push({ station: at.station, ...tile, reach: 1 });
    }
    this.board = new PriceBoard(this, BOARD_AT.x * TILE, (BOARD_AT.y + 1) * TILE);
    for (let i = 0; i < PriceBoard.tiles; i++) {
      this.taken.push({ x: BOARD_AT.x + i, y: BOARD_AT.y });
    }
    this.browse();
    this.frame();
    this.ready = true;
  }

  /**
   * Sets how far the camera may go with the hero. A screen that takes in the
   * whole square shows it in the middle and stays there. On a smaller one
   * the camera follows, and far enough down that the hero is never under
   * what the page lays over the foot of the screen.
   */
  private frame(): void {
    const { square } = this;
    if (!square) return;
    fitCamera(this);
    const camera = this.cameras.main;
    const view = { width: this.scale.width / camera.zoom, height: this.scale.height / camera.zoom };
    const width = Math.max(square.width, view.width);
    const reach = HEADROOM + square.height + FOOT / camera.zoom;
    const fits = view.height >= reach;
    camera.setBounds(
      (square.width - width) / 2,
      fits ? (square.height - view.height) / 2 : -HEADROOM,
      width,
      fits ? view.height : reach,
    );
  }

  update(time: number): void {
    const { session, square } = this;
    if (session.inRun()) {
      this.station = undefined;
      return void this.scene.switch("play");
    }
    if (!square) return;
    square.update(time);
    // The hero on the square is the debtor picked to go down next.
    if (this.hero?.hero !== session.chosen) {
      const swapped = !!this.hero;
      this.hero?.destroy();
      this.hero = new HeroActor(this, session.chosen, this.tile.x, this.tile.y);
      // Following someone new would cut straight to them. The camera stays
      // where it is and glides on, as it did behind the one before.
      const camera = this.cameras.main;
      const { scrollX, scrollY } = camera;
      camera.startFollow(this.hero.sprite, true, 0.2, 0.2);
      if (swapped) camera.setScroll(scrollX, scrollY);
    }
    const direction = this.walking!.held();
    if (direction !== undefined && time >= this.readyAt) {
      this.facing = direction;
      const to = ahead(this.tile.x, this.tile.y, direction);
      const free =
        !square.isWall(to.x, to.y) && !this.taken.some((t) => t.x === to.x && t.y === to.y);
      if (free) {
        this.tile = to;
        this.readyAt = time + STEP_MS;
        this.walking!.footstep();
      }
    }
    this.hero.update(this.tile.x, this.tile.y, this.facing, STEP_MS);
    const { x, y } = this.tile;
    this.station = this.stations.find(
      (s) => Math.abs(s.x - x) + Math.abs(s.y - y) <= s.reach,
    )?.station;
    this.usurers.forEach((usurer) => usurer.offer(this.station === "usurer"));
    this.keepers.forEach((keeper) => keeper.notice(this.hero!.sprite));
    this.board?.show(session.trade);
    this.ways.forEach(({ pointer, to }) => pointer.point(to));
  }
}
