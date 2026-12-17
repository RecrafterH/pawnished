import { isSome } from "@solana/kit";
import Phaser from "phaser";
import { Direction, type Monster, type PlayerState } from "../generated";
import { TILE } from "./dungeon";
import { SEAT_COLOURS } from "./seats";

/** Every hero and monster is drawn on one sheet of this shape: a row per facing. */
const COLUMNS = 20;
const ROWS = [Direction.Down, Direction.Up, Direction.Right, Direction.Left];
const CELL = { size: 48, feet: { x: 24, y: 43 } };
/** A monster's attack has its own, larger sheet, with the usual cell set into each frame. */
const ATTACK_CELL = { size: 96, columns: 8, inset: { x: 24, y: 20 } };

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

const HERO = "knight";
const SLIME = "gilded_slime";
const SLIME_ATTACK = "gilded_slime_attack";

export function loadActors(loader: Phaser.Loader.LoaderPlugin): void {
  const sheet = (key: string, size: number) =>
    loader.spritesheet(key, `assets/sprites/${key}_${size}.png`, {
      frameWidth: size,
      frameHeight: size,
    });
  sheet(HERO, CELL.size);
  sheet(SLIME, CELL.size);
  sheet(SLIME_ATTACK, ATTACK_CELL.size);
  loader.image("shadow", "assets/fx/shadow.png");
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
  add(HERO, CLIPS, COLUMNS);
  add(SLIME, CLIPS, COLUMNS);
  add(SLIME_ATTACK, ATTACK_CLIPS, ATTACK_CELL.columns, SLIME);
}

/** Where on a sheet's frame the feet are, as a share of the frame. */
function feetOf(frame: Phaser.Textures.Frame): { x: number; y: number } {
  const inset = frame.width === ATTACK_CELL.size ? ATTACK_CELL.inset : { x: 0, y: 0 };
  return {
    x: (inset.x + CELL.feet.x) / frame.width,
    y: (inset.y + CELL.feet.y) / frame.height,
  };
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
  readonly sprite: Phaser.GameObjects.Sprite;
  protected readonly shadow: Phaser.GameObjects.Image;
  protected tile: { x: number; y: number };
  /** Set while a clip plays that has to finish before the figure walks or stands again. */
  private busy = false;
  private after = () => {};
  protected facing = Direction.Down;

  constructor(
    protected readonly scene: Phaser.Scene,
    private readonly sheet: string,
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

  /** A short red blink for a hit taken. */
  protected wince(): void {
    this.sprite.setTint(0xff5c5c);
    this.scene.time.delayedCall(120, () => this.sprite.active && this.sprite.clearTint());
  }

  /** Keeps the shadow under the feet and the figure in front of what is behind it. */
  private settle(): void {
    this.shadow.setPosition(this.sprite.x, this.sprite.y).setDepth(this.sprite.y - 1);
    this.sprite.setDepth(this.sprite.y);
  }

  /** Sheets differ in size, so the feet are put back on the ground with every frame. */
  private plant(): void {
    const feet = feetOf(this.sprite.frame);
    this.sprite.setOrigin(feet.x, feet.y);
  }

  hide(): void {
    this.sprite.setVisible(false);
    this.shadow.setVisible(false);
  }

  destroy(): void {
    this.scene.tweens.killTweensOf(this.sprite);
    this.sprite.destroy();
    this.shadow.destroy();
  }
}

/** The player's own hero. */
export class HeroActor extends Actor {
  private fallen = false;

  constructor(scene: Phaser.Scene, x: number, y: number) {
    super(scene, HERO, x, y);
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

  hurt(): void {
    this.wince();
    this.act("hit");
  }

  fall(): void {
    if (this.fallen) return;
    this.fallen = true;
    // The last frame stays: the hero lies where they fell.
    this.act("death", () => {});
  }
}

/** Another player's hero, drawn from what the chain says about them. */
export class RivalActor extends HeroActor {
  private action: number;
  private health: number;

  constructor(scene: Phaser.Scene, player: PlayerState, health: number) {
    super(scene, player.x, player.y);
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

/** What a slime did since the last look, for the scene to put a sound or an effect to. */
export type SlimeEvent = "windup" | "hit" | "death";

/** A Gilded Slime, drawn from what the chain says about it. */
export class SlimeActor extends Actor {
  private health: number;
  private aiming = false;

  constructor(scene: Phaser.Scene, monster: Monster) {
    super(scene, SLIME, monster.x, monster.y);
    this.health = monster.health;
    if (monster.health === 0) this.hide();
  }

  /** Brings the picture in line with the monster and says what happened to it. */
  update(monster: Monster, ms: number): SlimeEvent | undefined {
    if (this.health === 0) return undefined;
    const from = { x: this.sprite.x, y: this.sprite.y };
    const wasAiming = this.aiming;
    const struck = monster.health < this.health;
    this.health = monster.health;
    this.aiming = isSome(monster.aim);

    if (monster.health === 0) {
      this.act("death", () => this.hide());
      return "death";
    }
    const moved = this.walkTo(monster.x, monster.y, ms);
    let event: SlimeEvent | undefined;
    if (struck) {
      // Knocked back: it slides away still facing the hero.
      this.wince();
      this.act("hit");
      event = "hit";
    } else if (moved) {
      const to = footing(monster.x, monster.y);
      this.facing = facingOf(to.x - from.x, to.y - from.y, this.facing);
      if (wasAiming) this.act("pounce");
    }
    if (isSome(monster.aim) && !wasAiming) {
      this.facing = monster.aim.value;
      event ??= "windup";
    }
    if (this.aiming) this.loop("windup");
    else this.rest();
    return event;
  }
}
