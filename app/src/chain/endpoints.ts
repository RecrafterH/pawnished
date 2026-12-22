import { address } from "@solana/kit";
import { Region } from "../generated";

/**
 * The team's wallet, which pays for what players do on Solana. The program
 * knows it as `HOUSE`, and the payer service signs with it.
 */
export const HOUSE = address("Cz7HWhYY7Kd46aNQx8KL6qRYXQtQ5RE82TBwWHnPJRhV");

/**
 * The payer service. A hosted page calls it where it stands, named in
 * `VITE_PAYER`; on a laptop the page's own server passes `/payer` on to it.
 */
export const PAYER = import.meta.env?.VITE_PAYER || "/payer";

/** Solana itself: lobbies open and runs close here. */
export const SOLANA = "https://rpc.magicblock.app/devnet";

/** Where anyone can look up what an address on Solana holds. */
export const explorer = (address: string): string =>
  `https://explorer.solana.com/address/${address}?cluster=devnet`;

/** A transaction on Solana's devnet, in its explorer. */
export const explorerTx = (signature: string): string =>
  `https://explorer.solana.com/tx/${signature}?cluster=devnet`;

/** MagicBlock's rollups, where a run is played. */
export const ROLLUPS: Record<Region, string> = {
  [Region.Asia]: "https://devnet-as.magicblock.app",
  [Region.Europe]: "https://devnet-eu.magicblock.app",
  [Region.America]: "https://devnet-us.magicblock.app",
  [Region.Private]: "https://devnet-tee.magicblock.app",
};

/** The private rollup takes nothing from a key that has not signed in to it. */
export const SIGNED_IN_ONLY = ROLLUPS[Region.Private];

/** How many answers from each rollup are timed, of which the quickest counts. */
const SAMPLES = 3;
/** How long one answer is waited for. A rollup that gives none counts as out of reach. */
const PING_MS = 5_000;
/** How often the rollups are timed again, more carefully, while the page is looked at. */
const AGAIN_MS = 60_000;
/** Another region is only gone to when it answers at least this much quicker, in percent. */
const SWITCH_PERCENT = 20;

/**
 * How long a rollup takes to answer, in milliseconds: the quickest of a few
 * answers, as one alone may have been held up on the way.
 */
async function ping(url: string, samples: number): Promise<number> {
  const ask = () =>
    fetch(url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getSlot" }),
      signal: AbortSignal.timeout(PING_MS),
    }).then((reply) => reply.arrayBuffer());
  try {
    // The first request also opens the connection, so only those after it are timed.
    await ask();
    let best = Infinity;
    for (let i = 0; i < samples; i++) {
      const sent = performance.now();
      await ask();
      best = Math.min(best, performance.now() - sent);
    }
    return best;
  } catch {
    return Infinity;
  }
}

/**
 * A region named in `VITE_REGION` is played in whatever answers fastest, for
 * trying one out. The scripts read this file too, and take it from their
 * own surroundings.
 */
const named = import.meta.env?.VITE_REGION ?? globalThis.process?.env.VITE_REGION ?? "";
const FIXED = {
  asia: Region.Asia,
  europe: Region.Europe,
  america: Region.America,
  private: Region.Private,
}[String(named).toLowerCase()];

/** The quickest region as last timed, and the timing under way if there is one. */
let nearest: Region | undefined;
let timing: Promise<Region | undefined> | undefined;
/** Whether the page has begun timing them again every minute. */
let timed = false;

/** Times the three public rollups, and keeps the quickest of them if any answered. */
function time(samples: number): Promise<Region | undefined> {
  return (timing ??= (async () => {
    const regions = [Region.Asia, Region.Europe, Region.America];
    const times = await Promise.all(regions.map((region) => ping(ROLLUPS[region], samples)));
    const best = Math.min(...times);
    const quickest = regions[times.indexOf(best)];
    // With none of them reached, what was known before still stands. Nor
    // does a new run go elsewhere for a few milliseconds: only for a clear gain.
    const kept = nearest === undefined ? Infinity : times[regions.indexOf(nearest)];
    if (best !== Infinity && best * 100 <= kept * (100 - SWITCH_PERCENT)) nearest = quickest;
    timing = undefined;
    return nearest;
  })());
}

/**
 * The region whose rollup answers fastest from here. The page times them as
 * it opens, quickly, as a way down may be waiting on it: one answer from
 * each. Then again more carefully, and every minute while it is looked at,
 * so a new run goes where the answers are quickest now. The private rollup
 * stands in one place, so nobody is sent there unasked.
 */
export async function nearestRegion(): Promise<Region> {
  if (FIXED !== undefined) return FIXED;
  if (nearest !== undefined) return nearest;
  const first = time(1);
  if (!timed && typeof document !== "undefined") {
    timed = true;
    void first.then(() => time(SAMPLES));
    setInterval(() => document.hidden || void time(SAMPLES), AGAIN_MS);
  }
  return (await first) ?? Region.Europe;
}
