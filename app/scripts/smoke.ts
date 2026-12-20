// Plays one solo run on devnet without a browser, through the same code the
// game uses. Needs the payer service: `pnpm payer`, then `pnpm smoke`.
import { readFileSync } from "node:fs";
import { generateKeyPairSigner } from "@solana/kit";
import { Heller } from "../src/chain/heller";
import type { Drawn } from "../src/chain/lobbies";
import { Session, type Kept } from "../src/chain/session";
import { Sponsor } from "../src/chain/sponsor";
import { ahead, Floor } from "../src/game/floor";
import { Direction, Dungeon, Kind, RoomSize } from "../src/generated";

const floorOf = ({ name, gate }: Drawn) =>
  new Floor(
    readFileSync(new URL(`../../programs/pawnished/maps/${name}.txt`, import.meta.url), "utf8"),
    gate,
  );
let remembered: Kept | null = null;
const session = new Session(
  await generateKeyPairSigner(),
  await Sponsor.find(process.env.PAYER ?? "http://127.0.0.1:8787"),
  await Heller.find(),
  { get: () => remembered, set: (kept) => (remembered = kept) },
  floorOf,
);
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const began = performance.now();
const clock = () => `${((performance.now() - began) / 1000).toFixed(1)} s`;

await session.enter(RoomSize.Solo, Dungeon.OldMint);
if (session.stage !== "playing") throw new Error(`could not enter: ${session.note}`);
console.log(`${clock()}: playing, hero on (${session.hero.x}, ${session.hero.y})`);

// A step away from where the hero came down and back again, whichever way
// the map the oracle drew leaves open.
const ways: [Direction, Direction][] = [
  [Direction.Left, Direction.Right],
  [Direction.Right, Direction.Left],
  [Direction.Up, Direction.Down],
  [Direction.Down, Direction.Up],
];
const open = ways.find(([out]) => {
  const next = ahead(session.hero.x, session.hero.y, out);
  return !session.floor!.isWall(next.x, next.y);
})!;
let steps = 0;
for (const direction of open) {
  while (!session.step(direction)) await sleep(5);
  steps += 1;
}
await sleep(1500);
const { hero, player } = session;
console.log(
  `${clock()}: ${steps} steps, hero on (${hero.x}, ${hero.y}), chain has (${player?.x}, ${player?.y}) after action ${player?.lastAction}`,
);
if (!player || player.x !== hero.x || player.y !== hero.y)
  throw new Error("the hero and the chain disagree");

// Then stand and fight: strike at whatever slime comes next to the hero.
const stage = () => session.stage as string;
let swings = 0;
while (stage() !== "over") {
  if (stage() === "idle") throw new Error(`the run broke: ${session.note}`);
  const { x, y } = session.hero;
  const direction = [Direction.Up, Direction.Right, Direction.Down, Direction.Left].find((d) => {
    const tile = ahead(x, y, d);
    return session.monsterAt(tile.x, tile.y);
  });
  if (direction !== undefined && stage() === "playing") {
    if (session.swing()?.length) {
      swings += 1;
      await sleep(300);
      const alive = session.monsters?.list.filter((m) => m.health > 0).length;
      const tile = ahead(x, y, direction);
      const struck = session.monsterAt(tile.x, tile.y);
      const foe = struck ? `${Kind[struck.kind]} with ${struck.health} left` : "foe down";
      console.log(
        `${clock()}: swing ${swings} at a ${foe}, health ${session.health()}, ${alive} monsters left, ${session.player?.heller} units won`,
      );
    }
  }
  await sleep(20);
}
console.log(
  `${clock()}: over, ${session.broughtHome} units came back, ${session.pocket} in the wallet`,
);
process.exit(0);
