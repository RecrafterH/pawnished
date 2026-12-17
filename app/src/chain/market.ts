import { getAddressEncoder } from "@solana/kit";
import {
  MAX_PRESSURE_BPS,
  PRESSURE_EASE_BPS,
  PRICE_CEILING_BPS,
  PRICE_FLOOR_BPS,
  SALE_PRESSURE_BPS,
  TIDE_TICKS,
  type Market,
  type Run,
} from "../generated";

// The Merchant's price for dust, worked out the way the program does it, so
// the page can show a price and name its least before a sale is sent.

const WHOLE = 10_000n;
const u64 = (n: bigint) => BigInt.asUintN(64, n);

/** SplitMix64, as in the program. */
function scramble(n: bigint): bigint {
  let z = u64(n + 0x9e3779b97f4a7c15n);
  z = u64((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n);
  z = u64((z ^ (z >> 27n)) * 0x94d049bb133111ebn);
  return z ^ (z >> 31n);
}

const mark = (seed: bigint, wave: bigint) =>
  PRICE_FLOOR_BPS + (scramble(u64(seed + wave)) % (PRICE_CEILING_BPS - PRICE_FLOOR_BPS + 1n));

function tide(seed: bigint, tick: number): bigint {
  const [wave, into] = [BigInt(Math.floor(tick / TIDE_TICKS)), BigInt(tick % TIDE_TICKS)];
  const span = BigInt(TIDE_TICKS);
  return (mark(seed, wave) * (span - into) + mark(seed, wave + 1n) * into) / span;
}

function pressureAt(market: Market, tick: number): bigint {
  const eased = BigInt(Math.max(0, tick - market.tick)) * PRESSURE_EASE_BPS;
  return eased > market.pressure ? 0n : BigInt(market.pressure) - eased;
}

/** What the tide of a run grows from. */
export function tideSeed(run: Run): bigint {
  const creator = getAddressEncoder().encode(run.creator);
  const first = new DataView(creator.buffer, creator.byteOffset, 8).getBigUint64(0, true);
  return first ^ run.runId ^ run.endsAtSlot;
}

/** The price of dust at a tick, in hundredths of a percent of par. */
export function priceAt(market: Market, seed: bigint, tick: number): bigint {
  return (tide(seed, tick) * (WHOLE - pressureAt(market, tick))) / WHOLE;
}

/** The price a sale of this much dust goes at: the middle of before and after. */
export function salePrice(
  market: Market,
  seed: bigint,
  tick: number,
  dust: bigint,
  purse: bigint,
): bigint {
  const before = pressureAt(market, tick);
  const pressed = before + (dust * SALE_PRESSURE_BPS) / purse;
  const after = pressed < MAX_PRESSURE_BPS ? pressed : MAX_PRESSURE_BPS;
  return (tide(seed, tick) * (WHOLE - (before + after) / 2n)) / WHOLE;
}
