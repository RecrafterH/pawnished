import Phaser from "phaser";
import type { Session } from "../chain/session";
import { Direction, SLOTS_PER_SECOND, STEP_SLOTS, TILT_PERCENT, Gear } from "../generated";
import { animateActors, Bystander, HeroActor, loadActors } from "./actors";
import { aPiece, GOODS } from "../chain/market";
import { coins } from "../chain/heller";
import { WANTED_MS, wantedAt } from "../chain/session";
import { DOWN, loadBoard, PriceBoard, UP, type Page } from "./board";
import { Dungeon, fitCamera, GATE_LIT, MERCHANT_STALL, RUN_HEIGHT, TILE, TOWN } from "./dungeon";
import { ahead } from "./floor";
import { animateRun, loadRun, loadRunSounds } from "./play";
import { loadPointers, Pointer, POINTS } from "./pointer";
import { animateUsurer, loadUsurer, Usurer } from "./usurer";
import { loadWalking, Walking } from "./walking";
import { soundFiles } from "../sound";
import { TOUCHED } from "../touch";

/** A place in town where something can be done. */
export type Station = "gate" | "usurer" | "merchant" | "exchange" | "debtors";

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
  "prop:stall_cosmetics": { station: "exchange", below: 1 },
  bounty_board: { station: "debtors", below: 2 },
};
/**
 * The name plates that hang in the square: the marker each hangs over, and
 * how far above it, in pixels of the map. The Usurer needs none: he stands
 * taller than his stall, and a plate would hang in his face.
 */
const PLATES: Record<string, { plate: string; above: number; across?: number }> = {
  // The Usurer stands taller than his stall: his hangs from a bracket beside it.
  "landmark:usurer_stall": { plate: "usurer_hanging", above: -30, across: 70 },
  [MERCHANT_STALL]: { plate: "merchant", above: 24 },
  "npc:tollkeeper": { plate: "tollkeeper", above: 20 },
  "prop:stall_cosmetics": { plate: "pawn_exchange", above: 24 },
  bounty_board: { plate: "debtors", above: 4 },
};
/** Over everything that stands in the square. */
const PLATE_DEPTH = 900_000;
/** How the stalls of the townsfolk are named, each after who keeps it. */
const STALL = "prop:stall_";
/**
 * The price board stands on the square's right, beside the Tollkeeper
 * and clear of the card the page lays over the bottom corner:
 * the tile its posts end on.
 */
const BOARD_AT = { x: 11, y: 3 };
/** The Usurer stands taller than the wall behind him: the camera leaves this much above the square. */
const HEADROOM = 32;
/** How long the price board shows a page, and how often what stands on it is looked at again. */
const PAGE_MS = 7_000;
const BOARD_MS = 500;
/** A good at par stands at this. */
const PAR = 10_000n;
const CLOSES_KEY = "pawnished.closes";
const named = (name: string) => name[0].toUpperCase() + name.slice(1);

/**
 * What the goods stood at when the player's last run ended. The session
 * knows it until the page is loaded again, and the browser after that.
 */
function lastCloses(fresh?: bigint[]): bigint[] | undefined {
  if (fresh) {
    const kept = JSON.stringify(fresh.map(String));
    if (localStorage.getItem(CLOSES_KEY) !== kept) localStorage.setItem(CLOSES_KEY, kept);
    return fresh;
  }
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(CLOSES_KEY) ?? "null");
    const whole = Array.isArray(kept) && kept.length === GOODS.length;
    return whole ? kept.map((price) => BigInt(String(price))) : undefined;
  } catch {
    return undefined;
  }
}

/** The camera keeps the hero this far below the middle of the screen, in the map's pixels. */
const LOOK_UP = 1.5 * TILE;
const STEP_MS = (Number(STEP_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);
/** A square that would not load is asked for again after this long. */
const SQUARE_AGAIN_MS = 2_000;
/** About the height of the card and the panels the page lays over the foot of the screen, in its pixels. */
const FOOT = 230;
/** On a touched screen the line of what there is to say stands under the bar, about this high. */
const LINE = 40;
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
  private boardDue = 0;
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

  /** Whether the sounds of a run have been fetched. */
  private heard = false;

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
    for (const { plate } of Object.values(PLATES)) {
      this.load.image(`plate_${plate}`, `assets/ui/stall_plate_${plate}.png`);
    }
  }

  create(): void {
    animateActors(this.anims);
    animateUsurer(this.anims);
    animateRun(this.anims);
    // The square shows before its sounds are in: the run's come first, as
    // the way down waits for them, and then the square's own music.
    loadRunSounds(this.load);
    this.load.once(Phaser.Loader.Events.COMPLETE, () => {
      this.heard = true;
      this.load.audio(MUSIC.key, soundFiles(MUSIC.key));
      this.load.once(`filecomplete-audio-${MUSIC.key}`, () => {
        this.music = this.sound.add(MUSIC.key, { loop: true });
        this.strikeUp();
      });
      this.load.start();
    });
    this.load.start();
    this.walking = new Walking(this);
    this.events.on(Phaser.Scenes.Events.WAKE, this.strikeUp, this);
    this.events.on(Phaser.Scenes.Events.WAKE, this.browse, this);
    this.events.on(Phaser.Scenes.Events.SLEEP, () => this.music?.stop());

    this.cameras.main.setRoundPixels(true);
    this.scale.on(Phaser.Scale.Events.RESIZE, this.frame, this);
    this.lay();
  }

  /** Loads the square and lays it out. One that would not load is asked for again in a moment. */
  private lay(): void {
    Dungeon.load(this, TOWN).then(
      (square) => this.build(square),
      (error) => {
        console.error(error);
        this.time.delayedCall(SQUARE_AGAIN_MS, () => this.lay());
      },
    );
  }

  /**
   * Fades the music of the town in. A browser plays nothing before the first
   * key or click, and that may come when the player is already down below.
   */
  private strikeUp(): void {
    if (this.scene.isSleeping()) return;
    // Nor is it struck up for whoever is on the way back into a run.
    if (this.session.stage === "entering" || this.session.inRun()) return;
    if (this.sound.locked) {
      return void this.sound.once(Phaser.Sound.Events.UNLOCKED, this.strikeUp, this);
    }
    const music = this.music;
    if (!music) return;
    this.tweens.killTweensOf(music);
    music.play({ volume: 0 });
    this.tweens.add({ targets: music, volume: MUSIC.volume, duration: MUSIC.fadeMs });
  }

  /**
   * What the price board says just now. It turns its pages by the clock:
   * the good the next runs are after, what the goods stood at when the
   * player's last run ended, the cheapest tickets on offer, and what was
   * sold last.
   */
  private page(): Page {
    const { session } = this;
    const now = Date.now();
    const left = WANTED_MS - (now % WANTED_MS);
    const [minutes, seconds] = [Math.floor(left / 60_000), Math.floor(left / 1000) % 60];
    const wanted: Page = {
      caption: "WANTED BELOW",
      rows: [
        { left: named(GOODS[wantedAt(now)].name), colour: UP },
        { left: `drops ${TILT_PERCENT}% more` },
        { left: `changes in ${minutes}:${String(seconds).padStart(2, "0")}` },
      ],
    };

    const closes = lastCloses(session.closes);
    const closed: Page[] = closes
      ? [
          {
            caption: "YOUR LAST CLOSE",
            rows: GOODS.map(({ good, name }) => {
              const above = closes[good] >= PAR;
              return {
                left: named(name),
                right: `${aPiece(good, closes[good])} ${above ? "▲" : "▼"}`,
                colour: above ? UP : DOWN,
              };
            }),
          },
        ]
      : [];

    // One row a kind, at its lowest price, the cheapest kinds first.
    const lowest = new Map<Gear, bigint>();
    for (const { gear, price } of session.lots) {
      if (price < (lowest.get(gear) ?? price + 1n)) lowest.set(gear, price);
    }
    const offers = [...lowest]
      .sort(([, a], [, b]) => Number(a - b))
      .slice(0, 3)
      .map(([gear, price]) => ({ left: Gear[gear], right: coins(price) }));

    const { sales } = session.trade;
    const sold = sales.slice(0, 3).map((sale, at) => {
      // Against what the same kind went for the time before.
      const before = sales.slice(at + 1).find(({ gear }) => gear === sale.gear);
      const same = !before || before.price === sale.price;
      const dearer = !same && sale.price > before.price;
      return {
        left: Gear[sale.gear],
        right: `${coins(sale.price)}${same ? "" : dearer ? " ▲" : " ▼"}`,
        colour: same ? undefined : dearer ? UP : DOWN,
      };
    });

    const pages = [
      wanted,
      ...closed,
      { caption: "ON OFFER", rows: offers.length ? offers : [{ left: "No offers yet" }] },
      { caption: "LAST SOLD", rows: sold.length ? sold : [{ left: "No sales yet" }] },
    ];
    return pages[Math.floor(now / PAGE_MS) % pages.length];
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
        const beside = x + width / 2 + (hung.across ?? 0);
        const plate = this.add.image(beside, y - hung.above, `plate_${hung.plate}`);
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
   * Sets how the camera shows the square: as close as a dungeon. A screen
   * that takes in the whole square shows it in the middle of what the page
   * leaves free above its foot, and stays there. On a smaller one the
   * camera follows the hero and looks a little ahead of them up the
   * square, so the gate and the Usurer are in view from where they come up.
   */
  private frame(): void {
    const { square } = this;
    if (!square) return;
    fitCamera(this, RUN_HEIGHT);
    const camera = this.cameras.main;
    // The square is small enough to be seen whole. Where the dungeon's zoom
    // would cut its sides off, the town steps back just far enough to fill
    // the window from side to side, and no further. On a phone it stays at
    // twice its size like the dungeon, and the camera follows the hero.
    camera.setZoom(Math.max(2, Math.min(camera.zoom, this.scale.width / square.width)));
    const view = { width: this.scale.width / camera.zoom, height: this.scale.height / camera.zoom };
    const width = Math.max(square.width, view.width);
    const foot = FOOT / camera.zoom;
    const top = HEADROOM + (TOUCHED ? LINE / camera.zoom : 0);
    const reach = top + square.height + foot;
    const fits = view.height >= reach;
    // The square stands in the middle of what the bar and the foot leave free.
    const above = Math.max(top, (view.height - foot + top - HEADROOM - square.height) / 2);
    camera.setBounds((square.width - width) / 2, -above, width, fits ? view.height : reach);
  }

  update(time: number): void {
    const { session, square } = this;
    if (session.inRun()) {
      this.station = undefined;
      // Nobody goes down before the dungeon can be heard.
      if (this.heard) this.scene.switch("play");
      return;
    }
    // Whoever turned out to be on the square after all hears it now.
    if (this.music && !this.music.isPlaying && !this.sound.locked) this.strikeUp();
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
      camera.startFollow(this.hero.sprite, true, 0.2, 0.2, 0, LOOK_UP);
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
        this.walking!.stepped();
      }
    }
    this.hero.update(this.tile.x, this.tile.y, this.facing, STEP_MS);
    const { x, y } = this.tile;
    this.station = this.stations.find(
      (s) => Math.abs(s.x - x) + Math.abs(s.y - y) <= s.reach,
    )?.station;
    this.usurers.forEach((usurer) => usurer.offer(this.station === "usurer"));
    this.keepers.forEach((keeper) => keeper.notice(this.hero!.sprite));
    // The board turns its pages by the clock, not by the frame.
    if (time >= this.boardDue) {
      this.boardDue = time + BOARD_MS;
      this.board?.show(this.page());
    }
    this.ways.forEach(({ pointer, to }) => pointer.point(to));
  }
}
