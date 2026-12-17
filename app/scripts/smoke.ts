// Plays one solo run on devnet without a browser, through the same code the
// game uses. Needs the payer service: `pnpm payer`, then `pnpm smoke`.
import { readFileSync } from "node:fs";
import { generateKeyPairSigner, type Address } from "@solana/kit";
import { Heller } from "../src/chain/heller";
import { Session } from "../src/chain/session";
import { Sponsor } from "../src/chain/sponsor";
import { ahead, Floor } from "../src/game/floor";
import { Direction, RoomSize } from "../src/generated";

const floor = new Floor(
  readFileSync(new URL("../../programs/pawnbound/maps/old_mint_duel.txt", import.meta.url), "utf8"),
);
let remembered: Address | null = null;
const session = new Session(
  await generateKeyPairSigner(),
  await Sponsor.find(process.env.PAYER ?? "http://127.0.0.1:8787"),
  await Heller.find(),
  { get: () => remembered, set: (run) => (remembered = run) },
  () => floor,
);
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const began = performance.now();
const clock = () => `${((performance.now() - began) / 1000).toFixed(1)} s`;

await session.enter(RoomSize.Solo);
if (session.stage !== "playing") throw new Error(`could not enter: ${session.note}`);
console.log(`${clock()}: playing, hero on (${session.hero.x}, ${session.hero.y})`);

// Out of the slimes' sight and back: left along the corridor, then right.
let steps = 0;
for (const direction of [
  Direction.Left,
  Direction.Left,
  Direction.Left,
  Direction.Right,
  Direction.Right,
  Direction.Right,
]) {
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

// Then stand and fight: turn to whatever slime comes next to the hero and strike.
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
    session.step(direction);
    if (session.swing() === "struck") {
      swings += 1;
      await sleep(300);
      const alive = session.monsters?.list.filter((m) => m.health > 0).length;
      console.log(
        `${clock()}: swing ${swings}, health ${session.health()}, ${alive} slimes left, ${session.player?.heller} units won`,
      );
    }
  }
  await sleep(20);
}
console.log(
  `${clock()}: over, ${session.broughtHome} units came back, ${session.pocket} in the wallet`,
);
process.exit(0);
