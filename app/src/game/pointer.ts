import Phaser from "phaser";

/**
 * The arrow is a chevron drawn pointing right, with a second frame it
 * pulses to, and behind it a small picture of what it points at: the gate
 * or the Merchant. One that warns has no picture and is ember.
 */
const CHEVRON = { key: "edge_chevron", file: "ui/edge_chevron_24.png", size: 24, pulseMs: 450 };
const ICONS = { key: "edge_icons", file: "ui/edge_icons_16.png", size: 16, behind: 20 };
export const POINTS = { gate: 0, merchant: 1 };
const EMBER = 0xff5c5c;
/** How far in from each edge of the screen an arrow stays, in the page's pixels, clear of what the page lays there. */
const INSET = { top: 84, side: 28, bottom: 200 };
/** Over everything on the map. */
const DEPTH = 1_000_000;

export function loadPointers(loader: Phaser.Loader.LoaderPlugin): void {
  for (const { key, file, size } of [CHEVRON, ICONS]) {
    loader.spritesheet(key, `assets/${file}`, { frameWidth: size, frameHeight: size });
  }
}

/** An arrow at the edge of the screen, toward something on the map that is out of sight. */
export class Pointer {
  private readonly arrow: Phaser.GameObjects.Image;
  private readonly icon?: Phaser.GameObjects.Image;

  /** Toward one of `POINTS`, or toward a danger if none is named. */
  constructor(
    private readonly scene: Phaser.Scene,
    what?: number,
  ) {
    this.arrow = scene.add.image(0, 0, CHEVRON.key).setDepth(DEPTH).setVisible(false);
    if (what === undefined) this.arrow.setTint(EMBER);
    else this.icon = scene.add.image(0, 0, ICONS.key, what).setDepth(DEPTH).setVisible(false);
  }

  /** Points at a place on the map, in its pixels. Nothing to point at, or the place in view, and the arrow is gone. */
  point(to?: { x: number; y: number }): void {
    const camera = this.scene.cameras.main;
    const view = camera.worldView;
    const shown = !!to && !view.contains(to.x, to.y);
    this.arrow.setVisible(shown);
    this.icon?.setVisible(shown);
    if (!to || !shown) return;
    const x = Phaser.Math.Clamp(
      to.x,
      view.x + INSET.side / camera.zoom,
      view.right - INSET.side / camera.zoom,
    );
    const y = Phaser.Math.Clamp(
      to.y,
      view.y + INSET.top / camera.zoom,
      view.bottom - INSET.bottom / camera.zoom,
    );
    const way = Math.atan2(to.y - y, to.x - x);
    this.arrow
      .setPosition(x, y)
      .setRotation(way)
      .setFrame(Math.floor(this.scene.time.now / CHEVRON.pulseMs) % 2);
    this.icon?.setPosition(x - Math.cos(way) * ICONS.behind, y - Math.sin(way) * ICONS.behind);
  }
}
