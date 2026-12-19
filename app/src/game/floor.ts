import { Direction } from "../generated";

/** The floor in front of each place a map has for its gate, as its file marks them. */
const SILLS = "ghij";

/**
 * A dungeon floor, read from the same text file the program is built with,
 * with its gate in one of the places the file has for it. As on chain, the
 * floor in front of that place is `g` and its doorway wall, and the other
 * places are open floor.
 */
export class Floor {
  readonly rows: string[];
  readonly width: number;
  readonly height: number;
  /** The floor in front of each of the Usurer's stalls. */
  private readonly stalls: { x: number; y: number }[] = [];
  /** The floor in front of the Merchant's stall. */
  private merchant = { x: 0, y: 0 };
  /** Where the dungeon's master sleeps: under the Old Mint, the floor in front of the coin press. */
  press = { x: 0, y: 0 };
  /** The floor in front of the gate. */
  gate = { x: 0, y: 0 };

  constructor(text: string, gate: number) {
    const [sill, doorway] = [SILLS[gate], SILLS[gate].toUpperCase()];
    const drawn = (mark: string) => (mark === sill ? "g" : mark === doorway ? "#" : ".");
    this.rows = text
      .trimEnd()
      .split("\n")
      .map((row) => row.replace(/[g-jG-J]/g, drawn));
    this.width = this.rows[0].length;
    this.height = this.rows.length;
    this.rows.forEach((row, y) => {
      for (let x = row.indexOf("u"); x >= 0; x = row.indexOf("u", x + 1))
        this.stalls.push({ x, y });
      if (row.includes("m")) this.merchant = { x: row.indexOf("m"), y };
      if (row.includes("p")) this.press = { x: row.indexOf("p"), y };
      if (row.includes("g")) this.gate = { x: row.indexOf("g"), y };
    });
  }

  /** Everything outside the map counts as wall, as it does on chain. */
  isWall(x: number, y: number): boolean {
    return this.rows[y]?.[x] === undefined || this.rows[y][x] === "#";
  }

  /** Whether the dungeon's master lies on a tile while he sleeps. The Dragon lies on nine. */
  underMaster(x: number, y: number): boolean {
    return "pP".includes(this.rows[y]?.[x] ?? "#");
  }

  /** Whether a tile burns whoever stands on it: molten gold, lava. */
  burns(x: number, y: number): boolean {
    return this.rows[y]?.[x] === "~";
  }

  /** Whether a tile is right in front of the gate. */
  atGate(x: number, y: number): boolean {
    return this.rows[y]?.[x] === "g";
  }

  /** Whether a tile is in front of a stall, or right next to that tile. */
  atStall(x: number, y: number): boolean {
    return this.stalls.some((stall) => Math.abs(stall.x - x) + Math.abs(stall.y - y) <= 1);
  }

  /** Whether a tile is in front of the Merchant's stall, or right next to that tile. */
  atMerchant(x: number, y: number): boolean {
    return Math.abs(this.merchant.x - x) + Math.abs(this.merchant.y - y) <= 1;
  }
}

/** The next tile in a direction. */
export function ahead(x: number, y: number, direction: Direction): { x: number; y: number } {
  switch (direction) {
    case Direction.Up:
      return { x, y: y - 1 };
    case Direction.Right:
      return { x: x + 1, y };
    case Direction.Down:
      return { x, y: y + 1 };
    case Direction.Left:
      return { x: x - 1, y };
  }
}
