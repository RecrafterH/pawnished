import { isSome } from "@solana/kit";
import Phaser from "phaser";
import { Direction, Kind, Spell, type Hero, type Monster, type PlayerState } from "../generated";
import { DEBTORS } from "../heroes";
import { LIGHT_DEPTH, TILE } from "./dungeon";
import { botName, SEAT_COLOURS } from "./seats";

/** Every hero and monster is drawn on one sheet of this shape: a row per facing. */
const COLUMNS = 20;
export const ROWS = [Direction.Down, Direction.Up, Direction.Right, Direction.Left];
const CELL = { size: 48, feet: { x: 24, y: 43 } };
/** A monster's attack has its own, larger sheet, with the usual cell set into each frame. */
const ATTACK_CELL = { size: 96, columns: 8, inset: { x: 24, y: 20 } };
/**
 * The Alpha stands two tiles high and the Dragon four wide: their sheets
 * have larger cells, laid out the same way. The Dragon's tile is the middle
 * of the nine he fills, so his feet are drawn a tile below it.
 */
type BigCell = {
  size: number;
  feet: { x: number; y: number };
  shadow: number;
  attack: { size: number; inset: { x: number; y: number } };
};
const ALPHA_CELL: BigCell = {
  size: 96,
  feet: { x: 48, y: 86 },
  shadow: 2,
  attack: { size: 160, inset: { x: 32, y: 32 } },
};
const DRAGON_CELL: BigCell = {
  size: 192,
  feet: { x: 96, y: 138 },
  shadow: 4,
  attack: { size: 256, inset: { x: 32, y: 32 } },
};
/** Where the feet are on a sheet whose cells are not the usual ones, in pixels. */
const FEET = new Map<string, { x: number; y: number }>();

/** How far a shield bash carries a hero's figure, in pixels, and how long each way. */
const BASH_MS = 70;
/** How far a hero leans into a tile they are kept off, as a share of a bash. */
const BUMP_LEAN = 0.5;
const BASH = {
  [Direction.Up]: { x: 0, y: -6 },
  [Direction.Right]: { x: 6, y: 0 },
  [Direction.Down]: { x: 0, y: 6 },
  [Direction.Left]: { x: -6, y: 0 },
};

/** How long a hero who is hit stays white: two frames. */
const HURT_MS = 66;
/**
 * A word over a figure's head: small, outlined, and drawn finer than the
 * tiles under it. A name is smaller still than what is said: it is there to
 * be found, not to be read across the fight.
 */
const TAG = {
  fontFamily: '"JetBrains Mono", monospace',
  fontSize: "6px",
  fontStyle: "bold",
  stroke: "#0b1418",
  strokeThickness: 2,
};
const NAME_TAG = { ...TAG, fontSize: "4.5px", strokeThickness: 1.5 };
const TAG_SHARPNESS = 5;
/**
 * A price on a head is a tag of its own over the name, framed in ember with
 * the coin before it, and drawn over the dark so that it reads in any light.
 */
const PRICE_TAG = { ...TAG, fontSize: "5px", strokeThickness: 0, color: "#e8e0cf" };
const PRICE = { pad: 2, coin: 1.4, height: 8, overName: 10, ember: 0xff5c5c, amber: 0xffb020 };
const TAG_HEIGHT = 40;
const TAG_LINE = 10;
const SAY_MS = 1800;

/** What a bot says, each once: going for a hero, after its first blow, and falling. */
const BOT_LINES = {
  windup: ["Your purse or mine.", "Nothing personal. I owe.", "He wants his coin."],
  strike: ["Put it on my account.", "All in, baby."],
  death: ["It was a good trade on paper.", "Tell the Usurer I tried."],
};

type Clip = { from: number; to: number; ms: number; loops?: boolean };
const CLIPS: Record<string, Clip> = {
  idle: { from: 0, to: 3, ms: 250, loops: true },
  walk: { from: 4, to: 9, ms: 66, loops: true },
  attack: { from: 10, to: 13, ms: 70 },
  hit: { from: 14, to: 14, ms: 180 },
  death: { from: 15, to: 19, ms: 110 },
};
const ATTACK_CLIPS: Record<string, Clip> = {
  windup: { from: 0, to: 1, ms: 250, loops: true },
  pounce: { from: 2, to: 7, ms: 70 },
};
/** The same two, cut from the attack frames of a monster's own sheet. */
const PLAIN_ATTACK_CLIPS: Record<string, Clip> = {
  windup: { from: 10, to: 11, ms: 250, loops: true },
  pounce: { from: 12, to: 13, ms: 110 },
};

/** A monster rising out of the floor: one row, ending on the first frame of its idle clip. */
const RISE = { frames: 6, ms: 80 };

/**
 * The Mintmaster is drawn on a sheet of his own: larger cells in one row,
 * which serves every facing. He wakes out of his sleep on it, too.
 */
const MINTMASTER = {
  sheet: "mintmaster",
  file: "sprites/mintmaster_112x84.png",
  cell: { width: 112, height: 84, feet: { x: 52, y: 76 } },
  /** His shadow, against anyone else's. */
  shadow: 2.5,
  clips: {
    idle: { from: 4, to: 7, ms: 250, loops: true },
    walk: { from: 8, to: 13, ms: 110, loops: true },
    windup: { from: 14, to: 14, ms: 250, loops: true },
    pounce: { from: 15, to: 17, ms: 90 },
    hit: { from: 18, to: 18, ms: 120 },
    death: { from: 19, to: 23, ms: 140 },
  } satisfies Record<string, Clip>,
  rise: { from: 0, to: 3, ms: 250 },
  /** He sleeps on the first cells of his rising. */
  sleep: { from: 0, to: 1, ms: 900 },
};

/**
 * Every other monster's sheet, and the file it rises out of the floor in.
 * One without fades in. An imp has no sheet for its attack: it winds up and
 * strikes on its own cells. A Werewolf under the moon is drawn on a sheet of
 * its own and attacks with the frames it always has.
 */
type Pack = Exclude<Kind, Kind.Mintmaster | Kind.Bot>;
type Sheet = { sheet: string; rise?: string; plain?: true; big?: BigCell; attacksAs?: string };
const ENRAGED: Sheet = { sheet: "werewolf_enraged", attacksAs: "werewolf" };
/** The Usurer's hounds, a sheet for each wave: the first, the fast ones and the last. */
const HOUNDS: Sheet[] = ["hellhound", "hellhound_fast", "hellhound_last"].map((sheet) => ({
  sheet,
}));
const MONSTERS: Record<Pack, Sheet> = {
  [Kind.Slime]: { sheet: "gilded_slime", rise: "fx/slime_rise_48.png" },
  [Kind.Hoarder]: { sheet: "hoarder", rise: "fx/hoarder_rise_48.png" },
  [Kind.Pinchbat]: { sheet: "pinchbat" },
  [Kind.Safeback]: { sheet: "safeback" },
  [Kind.Imp]: { sheet: "imp", plain: true },
  [Kind.Werewolf]: { sheet: "werewolf" },
  [Kind.Thornling]: { sheet: "thornling" },
  [Kind.Wisp]: { sheet: "wisp" },
  [Kind.Alpha]: { sheet: "alpha", big: ALPHA_CELL },
  [Kind.Wyrmling]: { sheet: "wyrmling" },
  [Kind.Golem]: { sheet: "gold_golem" },
  [Kind.Armoured]: { sheet: "imp_armoured" },
  [Kind.Dragon]: { sheet: "dragon", big: DRAGON_CELL },
  [Kind.Hound]: HOUNDS[0],
};
const SHEETS = [...Object.values(MONSTERS), ENRAGED, ...HOUNDS.slice(1)];

/**
 * A bot sits in a seat nobody took, and is drawn as a debtor: each seat's
 * bot as another one, under a name that says what it is.
 */
export type Bot = { seat: number; hero: Hero; name: string };
export const botOf = (seat: number): Bot => ({
  seat,
  hero: ((seat * 3 + 5) % Object.keys(DEBTORS).length) as Hero,
  name: botName(seat),
});

/** What changes how a monster is drawn: whether the moon is up, and how many waves of hounds are out. */
export type Sky = { moon: boolean; waves: number };
const CLEAR: Sky = { moon: false, waves: 0 };

function sheetOf(kind: Kind, { moon, waves }: Sky = CLEAR, bot?: Bot): string {
  if (kind === Kind.Mintmaster) return MINTMASTER.sheet;
  if (kind === Kind.Hound) return HOUNDS[Math.max(waves, 1) - 1].sheet;
  if (kind === Kind.Bot) return DEBTORS[bot!.hero].sheet;
  return kind === Kind.Werewolf && moon ? ENRAGED.sheet : MONSTERS[kind].sheet;
}
/**
 * What shows on a hero while a potion works, on the hero's own cell and
 * under their feet: streaks behind them under haste, a row per facing, and
 * a ring around them under strength.
 */
const HASTE = { sheet: "haste_trail", frames: 4, ms: 80 };
const STRENGTH = { sheet: "strength_aura", frames: 4, ms: 120 };

/** Those who stand about in town. They are drawn like heroes, and only ever stand. */
const TOWNSFOLK = ["merchant", "tollkeeper", "cosmetics"];
/**
 * The Merchant looks up when a hero comes near: his own short sheet, how
 * long each frame stays, and from how many tiles off he notices.
 */
const REACT = { sheet: "merchant_react", of: "merchant", frames: 4, ms: 130, tiles: 3 };

/** Where a hero falls: a flash at their feet, and how long they are drawn over everything. */
const FALL = { key: "fall_flash", size: 48, frames: 4, ms: 60, seenMs: 1000 };
/** Added to the depth of a figure that is drawn over the others near it. */
const OVER = 10_000;

/**
 * The ring on the floor under the player's own hero, which finds them in
 * any room and among others: its front arc brightens now and then, and it
 * turns to ember for a moment at a blow.
 */
export const RING = { key: "hero_ring", hurt: "hero_ring_hurt", everyMs: 600, hurtMs: 150 };

export function loadActors(loader: Phaser.Loader.LoaderPlugin): void {
  loader.spritesheet(FALL.key, `assets/fx/${FALL.key}_${FALL.size}.png`, {
    frameWidth: FALL.size,
    frameHeight: FALL.size,
  });
  const sheet = (key: string, size: number) =>
    loader.spritesheet(key, `assets/sprites/${key}_${size}.png`, {
      frameWidth: size,
      frameHeight: size,
    });
  for (const hero of Object.values(DEBTORS)) sheet(hero.sheet, CELL.size);
  for (const one of TOWNSFOLK) sheet(one, CELL.size);
  sheet(REACT.sheet, CELL.size);
  for (const { sheet: monster, rise, plain, big, attacksAs } of SHEETS) {
    const [cell, attack] = big ? [big, big.attack] : [CELL, ATTACK_CELL];
    sheet(monster, cell.size);
    if (big) FEET.set(monster, cell.feet);
    if (!plain && !attacksAs) {
      sheet(`${monster}_attack`, attack.size);
      const feet = { x: attack.inset.x + cell.feet.x, y: attack.inset.y + cell.feet.y };
      FEET.set(`${monster}_attack`, feet);
    }
    if (!rise) continue;
    loader.spritesheet(`${monster}_rise`, `assets/${rise}`, {
      frameWidth: CELL.size,
      frameHeight: CELL.size,
    });
  }
  for (const mark of [HASTE, STRENGTH]) {
    loader.spritesheet(mark.sheet, `assets/fx/${mark.sheet}_48.png`, {
      frameWidth: CELL.size,
      frameHeight: CELL.size,
    });
  }
  loader.spritesheet(MINTMASTER.sheet, `assets/${MINTMASTER.file}`, {
    frameWidth: MINTMASTER.cell.width,
    frameHeight: MINTMASTER.cell.height,
  });
  FEET.set(MINTMASTER.sheet, MINTMASTER.cell.feet);
  loader.image("shadow", "assets/fx/shadow.png");
  loader.spritesheet(RING.key, "assets/fx/hero_ring_32x14.png", {
    frameWidth: 32,
    frameHeight: 14,
  });
  loader.image(RING.hurt, "assets/fx/hero_ring_hurt_32x14.png");
}

export function animateActors(anims: Phaser.Animations.AnimationManager): void {
  const add = (sheet: string, clips: Record<string, Clip>, columns: number, prefix = sheet) => {
    for (const [name, { from, to, ms, loops }] of Object.entries(clips)) {
      ROWS.forEach((facing, row) =>
        anims.create({
          key: `${prefix}.${name}.${facing}`,
          frames: anims.generateFrameNumbers(sheet, {
            start: row * columns + from,
            end: row * columns + to,
          }),
          duration: (to - from + 1) * ms,
          repeat: loops ? -1 : 0,
        }),
      );
    }
  };
  for (const { sheet } of Object.values(DEBTORS)) {
    add(sheet, CLIPS, COLUMNS);
    // A bot draws back and strikes on the frames a hero swings with.
    add(sheet, PLAIN_ATTACK_CLIPS, COLUMNS);
  }
  for (const one of TOWNSFOLK) add(one, { idle: CLIPS.idle }, COLUMNS);
  anims.create({
    key: FALL.key,
    frames: anims.generateFrameNumbers(FALL.key, { start: 0, end: FALL.frames - 1 }),
    duration: FALL.frames * FALL.ms,
  });
  anims.create({
    key: `${REACT.of}.react.${Direction.Down}`,
    frames: anims.generateFrameNumbers(REACT.sheet, { start: 0, end: REACT.frames - 1 }),
    duration: REACT.frames * REACT.ms,
  });
  ROWS.forEach((facing, row) =>
    anims.create({
      key: `${HASTE.sheet}.${facing}`,
      frames: anims.generateFrameNumbers(HASTE.sheet, {
        start: row * HASTE.frames,
        end: (row + 1) * HASTE.frames - 1,
      }),
      duration: HASTE.frames * HASTE.ms,
      repeat: -1,
    }),
  );
  anims.create({
    key: STRENGTH.sheet,
    frames: anims.generateFrameNumbers(STRENGTH.sheet),
    duration: STRENGTH.frames * STRENGTH.ms,
    repeat: -1,
  });
  for (const { sheet, rise, plain, attacksAs = sheet } of SHEETS) {
    add(sheet, CLIPS, COLUMNS);
    if (plain) add(sheet, PLAIN_ATTACK_CLIPS, COLUMNS);
    else add(`${attacksAs}_attack`, ATTACK_CLIPS, ATTACK_CELL.columns, sheet);
    if (!rise) continue;
    anims.create({
      key: `${sheet}.rise`,
      frames: anims.generateFrameNumbers(`${sheet}_rise`),
      duration: RISE.frames * RISE.ms,
    });
  }
  // His one row is every row.
  add(MINTMASTER.sheet, MINTMASTER.clips, 0);
  const { from, to, ms } = MINTMASTER.rise;
  anims.create({
    key: `${MINTMASTER.sheet}.rise`,
    frames: anims.generateFrameNumbers(MINTMASTER.sheet, { start: from, end: to }),
    duration: (to - from + 1) * ms,
  });
  const { sleep } = MINTMASTER;
  anims.create({
    key: `${MINTMASTER.sheet}.sleep`,
    frames: anims.generateFrameNumbers(MINTMASTER.sheet, { start: sleep.from, end: sleep.to }),
    duration: (sleep.to - sleep.from + 1) * sleep.ms,
    repeat: -1,
  });
}

const ASLEEP_TINT = 0x6f7aa8;

/**
 * A dungeon's master asleep on a tile, as he lies until the dice wake him.
 * The Mintmaster has cells for it. The Alpha and the Dragon lie still in
 * the dark.
 */
export function sleepingMaster(
  scene: Phaser.Scene,
  master: Kind,
  x: number,
  y: number,
): Phaser.GameObjects.Sprite {
  const at = footing(x, y);
  const sprite = scene.add.sprite(at.x, at.y, sheetOf(master)).setDepth(at.y);
  const feet = feetOf(sprite.frame);
  sprite.setOrigin(feet.x, feet.y);
  if (master === Kind.Mintmaster) return sprite.play(`${MINTMASTER.sheet}.sleep`);
  return sprite.setTint(ASLEEP_TINT);
}

/** Where on a sheet's frame the feet are, as a share of the frame. */
function feetOf(frame: Phaser.Textures.Frame): { x: number; y: number } {
  const feet = FEET.get(frame.texture.key) ?? CELL.feet;
  return { x: feet.x / frame.width, y: feet.y / frame.height };
}

/** The point of a tile a figure's feet stand on. */
const footing = (x: number, y: number) => ({ x: x * TILE + TILE / 2, y: (y + 1) * TILE });

function facingOf(dx: number, dy: number, otherwise: Direction): Direction {
  if (dx === 0 && dy === 0) return otherwise;
  if (Math.abs(dx) >= Math.abs(dy)) return dx > 0 ? Direction.Right : Direction.Left;
  return dy > 0 ? Direction.Down : Direction.Up;
}

/** A figure on the map: a sprite with its shadow that walks from tile to tile. */
class Actor {
  /** The colour the figure is dyed in, if any. */
  protected dyed?: number;
  readonly sprite: Phaser.GameObjects.Sprite;
  protected readonly shadow: Phaser.GameObjects.Image;
  protected tile: { x: number; y: number };
  /** A word over the figure's head: who a bot is, or what is on a hero's head. */
  private tag?: Phaser.GameObjects.Text;
  /** The price on the figure's head, over its name. */
  private price?: Phaser.GameObjects.Container;
  /** What the figure says, for a moment, above that. */
  private bubble?: Phaser.GameObjects.Text;
  /** Set while a clip plays that has to finish before the figure walks or stands again. */
  private busy = false;
  private after = () => {};
  protected facing = Direction.Down;

  constructor(
    protected readonly scene: Phaser.Scene,
    protected sheet: string,
    x: number,
    y: number,
  ) {
    const at = footing(x, y);
    this.tile = { x, y };
    this.shadow = scene.add.image(at.x, at.y, "shadow").setAlpha(0.5);
    this.sprite = scene.add.sprite(at.x, at.y, sheet);
    this.sprite.on(Phaser.Animations.Events.ANIMATION_START, () => this.plant());
    this.sprite.on(Phaser.Animations.Events.ANIMATION_UPDATE, () => this.plant());
    this.sprite.on(Phaser.Animations.Events.ANIMATION_COMPLETE, () => {
      if (!this.busy) return;
      this.busy = false;
      this.after();
    });
    this.rest();
    this.settle();
  }

  private get moving(): boolean {
    return this.scene.tweens.isTweening(this.sprite);
  }

  /** Slides to a tile. Returns whether that is somewhere new. */
  protected walkTo(x: number, y: number, ms: number): boolean {
    if (x === this.tile.x && y === this.tile.y) return false;
    this.tile = { x, y };
    this.scene.tweens.killTweensOf(this.sprite);
    this.scene.tweens.add({
      targets: this.sprite,
      ...footing(x, y),
      duration: ms,
      onUpdate: () => this.settle(),
    });
    return true;
  }

  /**
   * Plays a clip once and holds the figure in it until it is through. A clip
   * cut short by the next one never gets to its `then`.
   */
  protected act(clip: string, then: () => void = () => this.rest()): void {
    this.busy = true;
    this.after = then;
    this.sprite.play(`${this.sheet}.${clip}.${this.facing}`);
  }

  /** Loops a clip for as long as nothing else is asked for. */
  protected loop(clip: string): void {
    if (!this.busy) this.sprite.play(`${this.sheet}.${clip}.${this.facing}`, true);
  }

  /** Walking while on the way, standing otherwise. */
  protected rest(): void {
    this.loop(this.moving ? "walk" : "idle");
  }

  /** A short blink in a colour: red for a hit taken. */
  protected blink(colour = 0xff5c5c, ms = 120): void {
    this.sprite.setTint(colour);
    this.scene.time.delayedCall(ms, () => this.sprite.active && this.dye(this.dyed));
  }

  /** Colours the figure for as long as something works on it. */
  protected dye(colour?: number): void {
    this.dyed = colour;
    if (colour === undefined) this.sprite.clearTint();
    else this.sprite.setTint(colour);
  }

  /** Puts a figure that was hidden on a tile: it rises out of the floor there. */
  protected rise(x: number, y: number): void {
    const at = footing(x, y);
    this.tile = { x, y };
    this.scene.tweens.killTweensOf(this.sprite);
    this.sprite.setPosition(at.x, at.y).setVisible(true);
    this.shadow.setVisible(true);
    this.settle();
    const clip = `${this.sheet}.rise`;
    if (!this.scene.anims.exists(clip)) {
      this.rest();
      // Counted apart from the figure: its first step ends every tween on it.
      this.sprite.setAlpha(0);
      this.scene.tweens.addCounter({
        from: 0,
        to: 1,
        duration: RISE.frames * RISE.ms,
        onUpdate: (tween) => this.sprite.active && this.sprite.setAlpha(tween.getValue() ?? 1),
      });
      return;
    }
    this.busy = true;
    this.after = () => this.rest();
    this.sprite.play(clip);
  }

  /** Writes a word over the figure's head, or with no word takes it away. */
  label(word: string, colour = "#e8e0cf"): void {
    if (word === (this.tag?.text ?? "")) return;
    this.tag ??= this.scene.add
      .text(0, 0, "", NAME_TAG)
      .setOrigin(0.5, 1)
      .setResolution(TAG_SHARPNESS);
    this.tag.setText(word).setColor(colour);
    this.settle();
  }

  /** Shows the price on the figure's head, or with no words takes it away. */
  priceTag(words: string): void {
    if (words === (this.price?.getData("words") ?? "")) return;
    this.price?.destroy();
    this.price = undefined;
    if (words) {
      const { scene } = this;
      const text = scene.add.text(0, 0, words, PRICE_TAG).setOrigin(0, 0.5);
      text.setResolution(TAG_SHARPNESS);
      const width = text.width + PRICE.coin * 2 + PRICE.pad * 3;
      const left = -width / 2;
      const frame = scene.add.rectangle(0, 0, width, PRICE.height, 0x0b1418, 0.92);
      frame.setStrokeStyle(0.5, PRICE.ember);
      const coin = scene.add.circle(left + PRICE.pad + PRICE.coin, 0, PRICE.coin, PRICE.amber);
      text.setX(left + PRICE.pad * 2 + PRICE.coin * 2);
      this.price = scene.add.container(0, 0, [frame, coin, text]).setData("words", words);
    }
    this.settle();
  }

  /** Has the figure say a line, which is gone again after a moment. */
  protected say(line: string): void {
    this.bubble?.destroy();
    const bubble = this.scene.add
      .text(0, 0, line, { ...TAG, color: "#ffb020" })
      .setOrigin(0.5, 1)
      .setResolution(TAG_SHARPNESS);
    this.bubble = bubble;
    this.settle();
    this.scene.time.delayedCall(SAY_MS, () => {
      bubble.destroy();
      if (this.bubble === bubble) this.bubble = undefined;
    });
  }

  /** Until when the figure is drawn over whatever stands in front of it. */
  protected over = 0;

  /** Keeps the shadow under the feet and the figure in front of what is behind it. */
  protected settle(): void {
    const { sprite } = this;
    this.shadow.setPosition(sprite.x, sprite.y).setDepth(sprite.y - 1);
    sprite.setDepth(sprite.y + (this.scene.time.now < this.over ? OVER : 0));
    this.tag
      ?.setPosition(sprite.x, sprite.y - TAG_HEIGHT)
      .setDepth(sprite.y + 1)
      .setVisible(sprite.visible && this.tag.text !== "");
    // The price stands over the name, or in its place where there is none.
    const above = this.tag?.text ? PRICE.overName : PRICE.height / 2;
    this.price
      ?.setPosition(sprite.x, sprite.y - TAG_HEIGHT - above)
      .setDepth(LIGHT_DEPTH + 2)
      .setVisible(sprite.visible);
    // What is said goes over the price, if there is one.
    const raised = this.price ? above + PRICE.height : TAG_LINE;
    this.bubble?.setPosition(sprite.x, sprite.y - TAG_HEIGHT - raised).setDepth(sprite.y + 1);
  }

  /** Sheets differ in size, so the feet are put back on the ground with every frame. */
  private plant(): void {
    const feet = feetOf(this.sprite.frame);
    this.sprite.setOrigin(feet.x, feet.y);
  }

  hide(): void {
    this.sprite.setVisible(false);
    this.shadow.setVisible(false);
    this.tag?.setVisible(false);
    this.price?.setVisible(false);
  }

  destroy(): void {
    this.scene.tweens.killTweensOf(this.sprite);
    this.sprite.destroy();
    this.shadow.destroy();
    this.tag?.destroy();
    this.price?.destroy();
    this.bubble?.destroy();
  }
}

/** A stall's picture is this high, and whoever keeps it has their cell this far below its upper edge. */
const SHOP = { size: 64, inset: 4 };

/** Someone who stands at their place in town, or keeps a stall. */
export class Bystander extends Actor {
  private near = false;

  /** Puts someone behind the counter of a stall, given by the marker it stands on. */
  static inShop(
    scene: Phaser.Scene,
    sheet: string,
    stall: { x: number; y: number; height: number },
  ): Bystander {
    const foot = stall.y + stall.height;
    const keeper = new Bystander(scene, sheet, 0, 0);
    keeper.sprite
      .setPosition(stall.x + SHOP.size / 2, foot - SHOP.size + SHOP.inset + CELL.feet.y)
      // In front of the stall's shelves, and behind whoever comes up to the counter.
      .setDepth(foot + 0.5);
    keeper.shadow.setVisible(false);
    return keeper;
  }

  /** Looks up once as a hero comes near, and again only after they have been away. */
  notice(hero: Phaser.GameObjects.Sprite): void {
    const { x, y } = this.sprite;
    const near = Phaser.Math.Distance.Between(x, y, hero.x, hero.y) <= REACT.tiles * TILE;
    if (near && !this.near && this.sheet === REACT.of) this.act("react");
    this.near = near;
  }
}

/** The player's own hero. */
export class HeroActor extends Actor {
  private fallen = false;
  private trail?: Phaser.GameObjects.Sprite;
  private aura?: Phaser.GameObjects.Sprite;

  constructor(
    scene: Phaser.Scene,
    readonly hero: Hero,
    x: number,
    y: number,
  ) {
    super(scene, DEBTORS[hero].sheet, x, y);
  }

  update(x: number, y: number, facing: Direction, ms: number): void {
    if (this.fallen) return;
    this.facing = facing;
    this.walkTo(x, y, ms);
    this.rest();
  }

  swing(): void {
    this.act("attack");
  }

  /**
   * Throws the body a little the way the hero faces and back: the knight
   * behind his shield. Only the picture leans. The figure stays on its
   * tile, so a step taken meanwhile is not disturbed.
   */
  bash(): void {
    this.lean(1);
  }

  /**
   * Leans a little toward a tile that something stands on, and back: the
   * hero tried to step and was in the way of it. Only the picture moves.
   */
  bump(): void {
    this.lean(BUMP_LEAN);
  }

  private lean(share: number): void {
    const { sprite } = this;
    const to = { x: BASH[this.facing].x * share, y: BASH[this.facing].y * share };
    const { displayOriginX: x, displayOriginY: y } = sprite;
    this.scene.tweens.addCounter({
      from: 0,
      to: 1,
      duration: BASH_MS,
      yoyo: true,
      onUpdate: (tween) => {
        const lean = tween.getValue() ?? 0;
        if (sprite.active) sprite.setDisplayOrigin(x - to.x * lean, y - to.y * lean);
      },
    });
  }

  /** A blow taken: the figure goes white for two frames, and never red. */
  hurt(): void {
    this.sprite.setTint(0xffffff).setTintMode(Phaser.TintModes.FILL);
    this.scene.time.delayedCall(HURT_MS, () => {
      if (!this.sprite.active) return;
      this.sprite.setTintMode(Phaser.TintModes.MULTIPLY);
      this.dye(this.dyed);
    });
    this.act("hit");
  }

  /** A long rose blink for health that came back. */
  mend(): void {
    this.blink(0xffb3c7, 350);
  }

  /** Shows which potions work on the hero right now, for everyone to see. */
  under(hasted: boolean, strong: boolean): void {
    this.trail = this.mark(this.trail, hasted, HASTE.sheet, `${HASTE.sheet}.${this.facing}`);
    this.aura = this.mark(this.aura, strong, STRENGTH.sheet, STRENGTH.sheet);
  }

  /** Keeps one of the marks under the hero's feet, or takes it away. */
  private mark(
    mark: Phaser.GameObjects.Sprite | undefined,
    shown: boolean,
    sheet: string,
    clip: string,
  ): Phaser.GameObjects.Sprite | undefined {
    if (!shown || !this.sprite.visible) {
      mark?.destroy();
      return undefined;
    }
    mark ??= this.scene.add
      .sprite(0, 0, sheet)
      .setOrigin(CELL.feet.x / CELL.size, CELL.feet.y / CELL.size);
    mark.play(clip, true);
    return mark.setPosition(this.sprite.x, this.sprite.y).setDepth(this.sprite.y - 0.5);
  }

  destroy(): void {
    this.under(false, false);
    super.destroy();
  }

  /** `own` is the player's hero, who stays in sight under whatever stands over them. */
  fall(own = false): void {
    if (this.fallen) return;
    this.fallen = true;
    // The last frame stays: the hero lies where they fell. For a moment
    // they are drawn over whatever felled them, with a flash at their feet.
    this.over = own ? Infinity : this.scene.time.now + FALL.seenMs;
    this.settle();
    const { x, y, depth } = this.sprite;
    const flash = this.scene.add.sprite(x, y, FALL.key).setDepth(depth - 0.5);
    flash.play(FALL.key).once(Phaser.Animations.Events.ANIMATION_COMPLETE, () => flash.destroy());
    this.act("death", () => {});
  }
}

/** Another player's hero, drawn from what the chain says about them. */
export class RivalActor extends HeroActor {
  private action: number;
  private health: number;
  private readonly seat: number;

  constructor(scene: Phaser.Scene, player: PlayerState, health: number) {
    super(scene, player.hero, player.x, player.y);
    this.seat = player.seat;
    // The hero keeps their own colours. The seat's colour lies under their feet.
    this.shadow
      .setTint(SEAT_COLOURS[player.seat])
      .setTintMode(Phaser.TintModes.FILL)
      .setAlpha(0.8)
      .setScale(1.25);
    this.action = player.lastAction;
    this.health = health;
    if (health === 0) this.fall();
  }

  /** Rings the rival in ember while a bounty is aimed at them, and in their seat's colour otherwise. */
  aim(on: boolean): void {
    this.shadow.setTint(on ? PRICE.ember : SEAT_COLOURS[this.seat]);
  }

  /**
   * Brings the picture in line with the player and the health they have
   * left. Says whether they were hit since the last look, or fell.
   */
  see(player: PlayerState, health: number, ms: number): "hit" | "fell" | undefined {
    if (player.leftAtSlot > 0n) {
      this.hide();
      return undefined;
    }
    const [dx, dy] = [player.x - this.tile.x, player.y - this.tile.y];
    this.update(player.x, player.y, facingOf(dx, dy, this.facing), ms);
    // A step or swing was counted and they stand where they stood: it was a swing.
    if (dx === 0 && dy === 0 && player.lastAction > this.action) this.swing();
    this.action = player.lastAction;
    const hit = health < this.health;
    this.health = health;
    if (!hit) return undefined;
    this.hurt();
    if (health > 0) return "hit";
    this.fall();
    return "fell";
  }
}

/** What a monster did since the last look, for the scene to put a sound or an effect to. */
export type MonsterEvent = "windup" | "strike" | "hit" | "death" | "woke" | "stole";

/** What a monster looks like under a hero's ability: frost, vines and fright. */
const SPELL_COLOURS = {
  [Spell.Slowed]: 0x9fd4ff,
  [Spell.Held]: 0x9fe08f,
  [Spell.Scared]: 0xfff3a0,
};

/** A monster, drawn from what the chain says about it. */
export class MonsterActor extends Actor {
  private health: number;
  private aiming = false;
  private laden = false;
  private readonly said = new Set<string>();

  /** `bot` is who it is drawn as, for the place in the list an empty seat's bot has. */
  constructor(
    scene: Phaser.Scene,
    monster: Monster,
    sky: Sky,
    private readonly bot?: Bot,
  ) {
    super(scene, sheetOf(monster.kind, sky, bot), monster.x, monster.y);
    this.health = monster.health;
    if (monster.health === 0) this.hide();
    else this.cast(monster.kind);
  }

  /** Gives the figure the shadow of what it is now, and a bot its seat's colour and its name. */
  private cast(kind: Kind): void {
    if (kind === Kind.Mintmaster) return void this.shadow.setScale(MINTMASTER.shadow);
    if (kind !== Kind.Bot) return void this.shadow.setScale(MONSTERS[kind].big?.shadow ?? 1);
    const colour = SEAT_COLOURS[this.bot!.seat];
    this.shadow.setTint(colour).setTintMode(Phaser.TintModes.FILL).setAlpha(0.8).setScale(1.25);
    this.label(this.bot!.name);
  }

  /** A pale glint: a blow that did nothing to it, or a hero who walked into it. */
  shrug(): void {
    this.blink(0xcfd8dc);
  }

  /**
   * Brings the picture in line with the monster and says what happened to
   * it. A Werewolf changes under the moon, and the hounds with every wave.
   */
  update(monster: Monster, ms: number, sky: Sky): MonsterEvent | undefined {
    const sheet = sheetOf(monster.kind, sky, this.bot);
    if (this.health === 0) {
      if (monster.health === 0) return undefined;
      // Awake again, somewhere else.
      this.health = monster.health;
      this.aiming = this.laden = false;
      this.sheet = sheet;
      this.cast(monster.kind);
      this.rise(monster.x, monster.y);
      return "woke";
    }
    if (sheet !== this.sheet) {
      this.sheet = sheet;
      this.rest();
    }
    const from = { x: this.sprite.x, y: this.sprite.y };
    const wasAiming = this.aiming;
    const struck = monster.health < this.health;
    this.health = monster.health;
    this.aiming = isSome(monster.aim);

    if (monster.health === 0) {
      this.label("");
      this.speak("death");
      this.act("death", () => this.hide());
      return "death";
    }
    const spell = monster.spellTicks > 0 ? SPELL_COLOURS[monster.spell] : undefined;
    if (spell !== this.dyed) this.dye(spell);
    // A wisp does not cross the floor between two places: it is gone, and there.
    const far = Math.abs(monster.x - this.tile.x) + Math.abs(monster.y - this.tile.y) > 1;
    const blinks = monster.kind === Kind.Wisp && far;
    if (blinks) this.rise(monster.x, monster.y);
    const moved = !blinks && this.walkTo(monster.x, monster.y, ms);
    let event: MonsterEvent | undefined;
    if (struck) {
      // Knocked back: it slides away still facing the hero.
      this.blink();
      this.act("hit");
      event = "hit";
    } else {
      if (moved) {
        const to = footing(monster.x, monster.y);
        this.facing = facingOf(to.x - from.x, to.y - from.y, this.facing);
      }
      // Its wind-up is over: a pounce, a swoop or a slam.
      if (wasAiming && !this.aiming) {
        this.act("pounce");
        event = "strike";
      }
    }
    // Where a Safeback's shell is turned matters, so the chain's word is taken for it.
    if (monster.kind === Kind.Safeback) this.facing = monster.facing;
    const laden = isSome(monster.robbed);
    if (laden && !this.laden) event ??= "stole";
    this.laden = laden;
    if (isSome(monster.aim) && !wasAiming) {
      this.facing = monster.aim.value;
      event ??= "windup";
    }
    if (this.aiming) this.loop("windup");
    else this.rest();
    if (event === "strike" || event === "windup") this.speak(event);
    return event;
  }

  /**
   * A bot's line for what it just did, said the first time only: said every
   * time, it is noise. Its seat picks which, so two bots do not echo each other.
   */
  private speak(at: keyof typeof BOT_LINES): void {
    // The place in the list is a bot's or an imp's: only the bot is drawn as a debtor.
    if (!this.bot || this.sheet !== DEBTORS[this.bot.hero].sheet || this.said.has(at)) return;
    this.said.add(at);
    const lines = BOT_LINES[at];
    this.say(lines[this.bot.seat % lines.length]);
  }
}
