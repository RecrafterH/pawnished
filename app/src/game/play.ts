import { isSome } from "@solana/kit";
import Phaser from "phaser";
import type { Session } from "../chain/session";
import { Direction, STEP_SLOTS, TICK_SLOTS, SLOTS_PER_SECOND, type Monster } from "../generated";
import { ahead, type Floor } from "./floor";

/** One tile on screen, before the camera's zoom. */
const TILE = 32;
const STEP_MS = (Number(STEP_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);
const TICK_MS = (Number(TICK_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);

const COLOR = {
  wall: 0x3a2f28,
  floor: 0x1f1a17,
  hero: 0x6fa8dc,
  fallen: 0x6b6b6b,
  slime: 0xd9a441,
  windUp: 0xe2572b,
  dazed: 0x8c7a4f,
  swing: 0xffffff,
  hurt: [192, 57, 43] as const,
};

const KEYS: [Direction, string[]][] = [
  [Direction.Up, ["UP", "W"]],
  [Direction.Right, ["RIGHT", "D"]],
  [Direction.Down, ["DOWN", "S"]],
  [Direction.Left, ["LEFT", "A"]],
];

const centre = (tile: number) => tile * TILE + TILE / 2;

/** The dungeon as the session has it, drawn with plain shapes for now. */
export class Play extends Phaser.Scene {
  private floor?: Floor;
  private ground!: Phaser.GameObjects.Graphics;
  private hero!: Phaser.GameObjects.Rectangle;
  private nose!: Phaser.GameObjects.Rectangle;
  private slimes: Phaser.GameObjects.Ellipse[] = [];
  private walk: { direction: Direction; keys: Phaser.Input.Keyboard.Key[] }[] = [];
  private strike!: Phaser.Input.Keyboard.Key;
  private health = 0;

  constructor(private readonly session: Session) {
    super("play");
  }

  create(): void {
    this.ground = this.add.graphics();
    this.hero = this.add
      .rectangle(0, 0, TILE * 0.6, TILE * 0.6, COLOR.hero)
      .setDepth(2)
      .setVisible(false);
    this.nose = this.add
      .rectangle(0, 0, TILE * 0.2, TILE * 0.2, COLOR.swing)
      .setDepth(3)
      .setVisible(false);

    const keyboard = this.input.keyboard!;
    this.walk = KEYS.map(([direction, names]) => ({
      direction,
      keys: names.map((name) => keyboard.addKey(name)),
    }));
    this.strike = keyboard.addKey("SPACE");
    this.cameras.main.setZoom(2).startFollow(this.hero, true, 0.15, 0.15);
  }

  update(): void {
    const { session } = this;
    if (!session.floor || session.stage === "idle" || session.stage === "entering") return;
    if (session.floor !== this.floor) this.lay(session.floor);

    if (Phaser.Input.Keyboard.JustDown(this.strike) && session.swing()) this.flash();
    const direction = this.heldDirection();
    if (direction !== undefined) session.step(direction);

    this.glide(this.hero, session.hero.x, session.hero.y, STEP_MS);
    const facing = ahead(0, 0, session.facing);
    this.nose.setPosition(this.hero.x + facing.x * TILE * 0.3, this.hero.y + facing.y * TILE * 0.3);

    const health = session.health();
    if (health < this.health) this.cameras.main.flash(120, ...COLOR.hurt);
    this.health = health;
    this.hero.setFillStyle(health > 0 ? COLOR.hero : COLOR.fallen);

    session.monsters?.list.forEach((monster, index) => this.show(monster, index));
  }

  /** Draws the walls once and puts the hero on their tile. */
  private lay(floor: Floor): void {
    this.floor = floor;
    this.ground
      .clear()
      .fillStyle(COLOR.wall)
      .fillRect(0, 0, floor.width * TILE, floor.height * TILE)
      .fillStyle(COLOR.floor);
    for (let y = 0; y < floor.height; y++) {
      for (let x = 0; x < floor.width; x++) {
        if (!floor.isWall(x, y))
          this.ground.fillRect(x * TILE + 1, y * TILE + 1, TILE - 2, TILE - 2);
      }
    }
    this.slimes.forEach((slime) => slime.destroy());
    this.slimes = [];
    this.health = this.session.health();
    this.hero
      .setPosition(centre(this.session.hero.x), centre(this.session.hero.y))
      .setVisible(true);
    this.nose.setVisible(true);
  }

  /** The direction key pressed last among those held down. */
  private heldDirection(): Direction | undefined {
    let latest: { direction: Direction; since: number } | undefined;
    for (const { direction, keys } of this.walk) {
      for (const key of keys) {
        if (key.isDown && key.timeDown > (latest?.since ?? 0))
          latest = { direction, since: key.timeDown };
      }
    }
    return latest?.direction;
  }

  private show(monster: Monster, index: number): void {
    const slime = (this.slimes[index] ??= this.add
      .ellipse(centre(monster.x), centre(monster.y), TILE * 0.7, TILE * 0.5, COLOR.slime)
      .setDepth(1));
    slime.setVisible(monster.health > 0);
    if (monster.health === 0) return;
    slime.setFillStyle(
      isSome(monster.aim) ? COLOR.windUp : monster.wait > 0 ? COLOR.dazed : COLOR.slime,
    );
    this.glide(slime, monster.x, monster.y, TICK_MS);
  }

  /** Slides a shape to a tile, unless it is on its way there already. */
  private glide(shape: Phaser.GameObjects.Shape, x: number, y: number, ms: number): void {
    const to = `${x},${y}`;
    if (shape.getData("to") === to) return;
    shape.setData("to", to);
    this.tweens.killTweensOf(shape);
    this.tweens.add({ targets: shape, x: centre(x), y: centre(y), duration: ms });
  }

  /** A blink on the tile the hero strikes. */
  private flash(): void {
    const { x, y } = ahead(this.session.hero.x, this.session.hero.y, this.session.facing);
    const blink = this.add
      .rectangle(centre(x), centre(y), TILE, TILE, COLOR.swing, 0.6)
      .setDepth(4);
    this.tweens.add({ targets: blink, alpha: 0, duration: 120, onComplete: () => blink.destroy() });
  }
}
