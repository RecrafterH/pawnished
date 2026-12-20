import Phaser from "phaser";
import { TILE } from "./dungeon";

/**
 * The price board in the square: its picture, and where the game writes on
 * it, in the picture's own pixels. Three rows, and a strip under them.
 */
const BOARD = {
  key: "price_board",
  file: "props/price_board_96x96.png",
  size: 96,
  rows: [26, 39, 52],
  left: 12,
  right: 84,
  strip: 66,
};
const TYPE = { fontFamily: '"JetBrains Mono", monospace', fontSize: "8px", fontStyle: "bold" };
/** Text is drawn finer than the tiles, or it could not be read at this size. */
const SHARPNESS = 4;
const [BONE, DIM] = ["#e8e0cf", "#a9baba"];
export const [UP, DOWN] = ["#9be15d", "#ff5c5c"];

/** One thing the board can say: up to three rows, and under them what they are. */
export type Page = {
  caption: string;
  rows: { left: string; right?: string; colour?: string }[];
};

export function loadBoard(loader: Phaser.Loader.LoaderPlugin): void {
  loader.image(BOARD.key, `assets/${BOARD.file}`);
}

/** The board itself. What is written on it, and when, is the square's business. */
export class PriceBoard {
  /** How many tiles wide the board stands. */
  static readonly tiles = BOARD.size / TILE;
  private readonly written: Phaser.GameObjects.Text[] = [];
  private shown = "";

  /** `x` is the board's left edge and `foot` the ground its posts stand on, in the map's pixels. */
  constructor(
    private readonly scene: Phaser.Scene,
    private readonly x: number,
    private readonly foot: number,
  ) {
    scene.add.image(x, foot, BOARD.key).setOrigin(0, 1).setDepth(foot);
  }

  /** Writes a page on the board, unless it stands there already. */
  show(page: Page): void {
    const key = JSON.stringify(page);
    if (key === this.shown) return;
    this.shown = key;
    this.written.forEach((one) => one.destroy());
    this.written.length = 0;
    const top = this.foot - BOARD.size;
    const write = (text: string, at: number, y: number, colour: string, right = false) => {
      const line = this.scene.add
        .text(this.x + at, top + y, text, { ...TYPE, color: colour })
        .setOrigin(right ? 1 : 0, 0.5)
        .setResolution(SHARPNESS)
        .setDepth(this.foot + 1);
      this.written.push(line);
    };
    page.rows.slice(0, BOARD.rows.length).forEach(({ left, right, colour }, row) => {
      // A row with nothing on its right is a remark, and written like one.
      write(left, BOARD.left, BOARD.rows[row], right === undefined ? DIM : BONE);
      if (right !== undefined) write(right, BOARD.right, BOARD.rows[row], colour ?? BONE, true);
    });
    write(page.caption, BOARD.left, BOARD.strip, DIM);
  }
}
