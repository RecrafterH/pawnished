import Phaser from "phaser";
import { TILE } from "./dungeon";

/** His sheet: a row of six frames for each thing he does. */
const SHEET = {
  key: "usurer",
  file: "sprites/usurer_64x80.png",
  width: 64,
  height: 80,
  columns: 6,
};
const CLIPS = {
  idle: { row: 0, ms: 180, loops: true },
  offer: { row: 1, ms: 110, loops: false },
  laugh: { row: 2, ms: 120, loops: true },
  collect: { row: 3, ms: 110, loops: false },
  vanish: { row: 4, ms: 90, loops: false },
  rage: { row: 5, ms: 120, loops: true },
};
/** A stall is this wide and high. He stands behind it, his hem hidden by the awning. */
const STALL = { size: 64, hemBelowTop: 36 };

export function loadUsurer(loader: Phaser.Loader.LoaderPlugin): void {
  loader.spritesheet(SHEET.key, `assets/${SHEET.file}`, {
    frameWidth: SHEET.width,
    frameHeight: SHEET.height,
  });
}

export function animateUsurer(anims: Phaser.Animations.AnimationManager): void {
  for (const [name, { row, ms, loops }] of Object.entries(CLIPS)) {
    anims.create({
      key: `${SHEET.key}.${name}`,
      frames: anims.generateFrameNumbers(SHEET.key, {
        start: row * SHEET.columns,
        end: (row + 1) * SHEET.columns - 1,
      }),
      duration: SHEET.columns * ms,
      repeat: loops ? -1 : 0,
    });
  }
}

/** The Usurer behind one of his stalls. He holds out a contract while someone stands before him. */
export class Usurer {
  private readonly sprite: Phaser.GameObjects.Sprite;
  private offering = false;

  /** `stall` is the top left corner of the stall, in pixels. */
  constructor(scene: Phaser.Scene, stall: { x: number; y: number }) {
    this.sprite = scene.add
      .sprite(stall.x + STALL.size / 2, stall.y + STALL.hemBelowTop, SHEET.key)
      .setOrigin(0.5, 1)
      // Just behind his stall, which is drawn at the depth of its lower edge.
      .setDepth(stall.y + STALL.size - 1)
      .play(`${SHEET.key}.idle`);
  }

  offer(offering: boolean): void {
    if (offering === this.offering) return;
    this.offering = offering;
    this.sprite.play(`${SHEET.key}.${offering ? "offer" : "idle"}`);
  }

  destroy(): void {
    this.sprite.destroy();
  }
}

/**
 * The Usurer out collecting. He rises from the floor, gloats where he
 * stands, and then comes on through walls and slimes alike.
 */
export class Collector {
  private readonly sprite: Phaser.GameObjects.Sprite;
  private out = false;
  private tile = { x: 0, y: 0 };

  constructor(private readonly scene: Phaser.Scene) {
    this.sprite = scene.add.sprite(0, 0, SHEET.key).setOrigin(0.5, 1).setVisible(false);
  }

  /** Follows him to the tile the chain has him on. One of his steps takes `stepMs`. */
  follow(tile: { x: number; y: number }, stepMs: number): void {
    const to = { x: tile.x * TILE + TILE / 2, y: (tile.y + 1) * TILE };
    if (!this.out) {
      this.out = true;
      this.tile = { x: tile.x, y: tile.y };
      this.scene.tweens.killTweensOf(this.sprite);
      this.sprite.off(Phaser.Animations.Events.ANIMATION_COMPLETE_KEY + `${SHEET.key}.vanish`);
      this.sprite.setPosition(to.x, to.y).setDepth(to.y).setVisible(true);
      // The way he goes, backwards: up out of the floor.
      this.sprite.playReverse(`${SHEET.key}.vanish`).chain(`${SHEET.key}.laugh`);
    } else if (tile.x !== this.tile.x || tile.y !== this.tile.y) {
      this.tile = { x: tile.x, y: tile.y };
      this.sprite.play(`${SHEET.key}.rage`, true);
      this.scene.tweens.add({
        targets: this.sprite,
        ...to,
        duration: stepMs,
        onUpdate: () => this.sprite.setDepth(this.sprite.y),
      });
    }
  }

  /** He goes back into the floor, counting his take first if he got what he came for. */
  leave(caught: boolean): void {
    if (!this.out) return;
    this.out = false;
    const { sprite } = this;
    if (caught) sprite.play(`${SHEET.key}.collect`).chain(`${SHEET.key}.vanish`);
    else sprite.play(`${SHEET.key}.vanish`);
    sprite.once(
      Phaser.Animations.Events.ANIMATION_COMPLETE_KEY + `${SHEET.key}.vanish`,
      () => !this.out && sprite.setVisible(false),
    );
  }
}
