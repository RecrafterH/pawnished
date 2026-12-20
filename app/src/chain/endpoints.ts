import { Region } from "../generated";

/** Solana itself: lobbies open and runs close here. */
export const SOLANA = "https://rpc.magicblock.app/devnet";

/** Where anyone can look up what an address on Solana holds. */
export const explorer = (address: string): string =>
  `https://explorer.solana.com/address/${address}?cluster=devnet`;

/** MagicBlock's rollups, where a run is played. */
export const ROLLUPS: Record<Region, string> = {
  [Region.Asia]: "https://devnet-as.magicblock.app",
  [Region.Europe]: "https://devnet-eu.magicblock.app",
  [Region.America]: "https://devnet-us.magicblock.app",
  [Region.Private]: "https://devnet-tee.magicblock.app",
};

/** The private rollup takes nothing from a key that has not signed in to it. */
export const SIGNED_IN_ONLY = ROLLUPS[Region.Private];

/** How long one request to a rollup takes, in milliseconds. */
async function ping(url: string): Promise<number> {
  const ask = () =>
    fetch(url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getSlot" }),
    }).then((reply) => reply.arrayBuffer());
  try {
    // The first request also opens the connection, so the second is timed.
    await ask();
    const sent = performance.now();
    await ask();
    return performance.now() - sent;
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

let nearest: Promise<Region> | undefined;

/**
 * The region whose rollup answers fastest from here. It is measured once
 * and kept: the page asks ahead of time, and no way down waits for it again.
 * The private rollup stands in one place, so nobody is sent there unasked.
 */
export function nearestRegion(): Promise<Region> {
  if (FIXED !== undefined) return Promise.resolve(FIXED);
  return (nearest ??= (async () => {
    const regions = [Region.Asia, Region.Europe, Region.America];
    const times = await Promise.all(regions.map((region) => ping(ROLLUPS[region])));
    const best = Math.min(...times);
    // With none of them reached there is nothing to keep.
    if (best === Infinity) nearest = undefined;
    return regions[times.indexOf(best)];
  })());
}
