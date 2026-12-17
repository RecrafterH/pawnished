import {
  MAX_PRESSURE_BPS,
  PRESSURE_EASE_BPS,
  SALE_PRESSURE_BPS,
  TIDE_TICKS,
  type Market,
} from "../generated";

// The Merchant's price for dust, worked out the way the program does it, so
// the page can show a price and name its least before a sale is sent.

const WHOLE = 10_000n;

/** Past the last mark the oracle has sent, the tide stands still. */
function markAt(market: Market, wave: number): bigint {
  return BigInt(market.marks[Math.min(Math.max(wave - market.wave, 0), 2)]);
}

/** The tide moves from one mark to the next in a straight line. */
function tide(market: Market, tick: number): bigint {
  const [wave, into] = [Math.floor(tick / TIDE_TICKS), BigInt(tick % TIDE_TICKS)];
  const span = BigInt(TIDE_TICKS);
  return (markAt(market, wave) * (span - into) + markAt(market, wave + 1) * into) / span;
}

function pressureAt(market: Market, tick: number): bigint {
  const eased = BigInt(Math.max(0, tick - market.tick)) * PRESSURE_EASE_BPS;
  return eased > market.pressure ? 0n : BigInt(market.pressure) - eased;
}

/** The price of dust at a tick, in hundredths of a percent of par. */
export function priceAt(market: Market, tick: number): bigint {
  return (tide(market, tick) * (WHOLE - pressureAt(market, tick))) / WHOLE;
}

/** The price a sale of this much dust goes at: the middle of before and after. */
export function salePrice(market: Market, tick: number, dust: bigint, purse: bigint): bigint {
  const before = pressureAt(market, tick);
  const pressed = before + (dust * SALE_PRESSURE_BPS) / purse;
  const after = pressed < MAX_PRESSURE_BPS ? pressed : MAX_PRESSURE_BPS;
  return (tide(market, tick) * (WHOLE - (before + after) / 2n)) / WHOLE;
}
