import Phaser from "phaser";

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
