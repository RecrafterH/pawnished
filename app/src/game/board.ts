import Phaser from "phaser";
import type { Trade } from "../chain/exchange";
import { coins } from "../chain/heller";
import { Gear } from "../generated";
import { TILE } from "./dungeon";

/**
 * The price board in the square: its picture, and where the game writes on
 * it, in the picture's own pixels. Three rows, and a strip for a chart.
 */
const BOARD = {
  key: "price_board",
  file: "props/price_board_96x96.png",
  size: 96,
  rows: [26, 39, 52],
  left: 12,
  right: 84,
  chart: { x: 11, y: 62, width: 73, height: 9 },
};
const TYPE = { fontFamily: '"JetBrains Mono", monospace', fontSize: "8px", fontStyle: "bold" };
/** Text is drawn finer than the tiles, or it could not be read at this size. */
const SHARPNESS = 4;
const [BONE, DIM, UP, DOWN] = ["#e8e0cf", "#a9baba", "#9be15d", "#ff5c5c"];

export function loadBoard(loader: Phaser.Loader.LoaderPlugin): void {
  loader.image(BOARD.key, `assets/${BOARD.file}`);
}

/**
 * What the Pawn Exchange sold last, hung out in the square: the three kinds
 * of ticket that changed hands most recently, each with its price and
 * whether that was more or less than the time before, and a line for the
 * newest kind's last prices.
 */
export class PriceBoard {
  /** How many tiles wide the board stands. */
  static readonly tiles = BOARD.size / TILE;
  private readonly written: Phaser.GameObjects.GameObject[] = [];
  private shown?: Trade;

  /** `x` is the board's left edge and `foot` the ground its posts stand on, in the map's pixels. */
  constructor(
    private readonly scene: Phaser.Scene,
    private readonly x: number,
    private readonly foot: number,
  ) {
    scene.add.image(x, foot, BOARD.key).setOrigin(0, 1).setDepth(foot);
  }

  /** Writes the board anew when the Exchange has been looked at again. */
  show(trade: Trade): void {
    if (trade === this.shown) return;
    this.shown = trade;
    this.written.forEach((one) => one.destroy());
    this.written.length = 0;
    const top = this.foot - BOARD.size;
    const write = (text: string, at: number, row: number, colour: string, right = false) => {
      const line = this.scene.add
        .text(this.x + at, top + BOARD.rows[row], text, { ...TYPE, color: colour })
        .setOrigin(right ? 1 : 0, 0.5)
        .setResolution(SHARPNESS)
        .setDepth(this.foot + 1);
      this.written.push(line);
    };
    const kinds = [...new Set(trade.sales.map((sale) => sale.gear))].slice(0, BOARD.rows.length);
    if (kinds.length === 0) return write("No sales yet", BOARD.left, 0, DIM);
    kinds.forEach((kind, row) => {
      const [last, before] = trade.sales.filter((sale) => sale.gear === kind);
      const moved =
        !before || before.price === last.price ? "" : last.price > before.price ? " ▲" : " ▼";
      write(Gear[kind], BOARD.left, row, BONE);
      const colour = moved === " ▲" ? UP : moved === " ▼" ? DOWN : BONE;
      write(`${coins(last.price)}${moved}`, BOARD.right, row, colour, true);
    });
    // The newest kind's prices, oldest on the left. One sale alone makes no line.
    const prices = trade.sales
      .filter((sale) => sale.gear === kinds[0])
      .map((sale) => Number(sale.price))
      .reverse();
    if (prices.length < 2) return;
    const [low, high] = [Math.min(...prices), Math.max(...prices)];
    const { chart } = BOARD;
    const line = this.scene.add.graphics().setDepth(this.foot + 1);
    line.lineStyle(1, Phaser.Display.Color.HexStringToColor(BONE).color);
    line.beginPath();
    prices.forEach((price, i) => {
      const part = high === low ? 0.5 : (price - low) / (high - low);
      const px = this.x + chart.x + (i * chart.width) / (prices.length - 1);
      const py = top + chart.y + (1 - part) * chart.height;
      if (i === 0) line.moveTo(px, py);
      else line.lineTo(px, py);
    });
    line.strokePath();
    this.written.push(line);
  }
}
