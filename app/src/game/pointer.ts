import Phaser from "phaser";

/** The arrows' sheet: one frame for the Merchant and one for the gate, each drawn pointing right. */
const ARROWS = { key: "edge_arrow", file: "ui/edge_arrow_24.png", size: 24 };
export const POINTS = { merchant: 0, gate: 1 };
/** How far in from each edge of the screen an arrow stays, in the page's pixels, clear of what the page lays there. */
const INSET = { top: 84, side: 28, bottom: 200 };
/** Over everything on the map. */
const DEPTH = 1_000_000;

export function loadPointers(loader: Phaser.Loader.LoaderPlugin): void {
  loader.spritesheet(ARROWS.key, `assets/${ARROWS.file}`, {
    frameWidth: ARROWS.size,
    frameHeight: ARROWS.size,
  });
}

/** An arrow at the edge of the screen, toward something on the map that is out of sight. */
export class Pointer {
  private readonly arrow: Phaser.GameObjects.Image;

  constructor(
    private readonly scene: Phaser.Scene,
    frame: number,
  ) {
    this.arrow = scene.add.image(0, 0, ARROWS.key, frame).setDepth(DEPTH).setVisible(false);
  }

  /** Points at a place on the map, in its pixels. Nothing to point at, or the place in view, and the arrow is gone. */
  point(to?: { x: number; y: number }): void {
    const camera = this.scene.cameras.main;
    const view = camera.worldView;
    if (!to || view.contains(to.x, to.y)) return void this.arrow.setVisible(false);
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
    this.arrow
      .setPosition(x, y)
      .setRotation(Math.atan2(to.y - y, to.x - x))
      .setVisible(true);
  }
}
