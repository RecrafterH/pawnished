import {
  DUST_CEILING_BPS,
  DUST_FLOOR_BPS,
  FEATHER_CEILING_BPS,
  FEATHER_FLOOR_BPS,
  FEATHER_PRESSURE_BPS,
  Good,
  H_E_L_L_E_R as HELLER,
  MAX_PRESSURE_BPS,
  PRESSURE_EASE_BPS,
  PRICE_CEILING_BPS,
  PRICE_FLOOR_BPS,
  SALE_PRESSURE_BPS,
  TIDE_TICKS,
  type Market,
} from "../generated";

// The Merchant's prices, worked out the way the program does it, so the
// page can show a price and name its least before a sale is sent.

const WHOLE = 10_000n;

/**
 * What monsters leave, as the page shows it. The program counts every good
 * by what it fetches at par. The page counts it in pieces: `piece` is what
 * one of them fetches at par, in HELLER, so a piece of plate is worth three
 * of dust. The band and the pressure of a sale are the program's.
 */
export const GOODS = [
  {
    good: Good.Dust,
    name: "dust",
    icon: "loot_gold_dust_32",
    colour: "#f0c15c",
    piece: 1n,
    band: [DUST_FLOOR_BPS, DUST_CEILING_BPS],
    pressure: SALE_PRESSURE_BPS,
    up: "A buyer from the surface wants dust",
    down: "The Mint has dust enough for now",
    from: "Slimes and chests leave it",
  },
  {
    good: Good.Plate,
    name: "plate",
    icon: "loot_lock_plate_32",
    colour: "#b4c4cc",
    piece: 3n,
    band: [PRICE_FLOOR_BPS, PRICE_CEILING_BPS],
    pressure: SALE_PRESSURE_BPS,
    up: "The Mintmaster's press runs hot",
    down: "The press is jammed",
    from: "It comes off whatever wears armour",
  },
  {
    good: Good.Feather,
    name: "feathers",
    icon: "loot_feather_32",
    colour: "#e8e0cf",
    piece: 2n,
    band: [FEATHER_FLOOR_BPS, FEATHER_CEILING_BPS],
    pressure: FEATHER_PRESSURE_BPS,
    up: "The Usurer is writing contracts",
    down: "The Usurer has quills to spare",
    from: "It comes off whatever flies",
  },
] as const;

/** How many pieces an amount at par comes to, to one place. */
export const pieces = (good: Good, par: bigint) =>
  (Number(par) / Number(GOODS[good].piece * HELLER)).toFixed(1);

/** What the Merchant pays for one piece at a price, in HELLER and to two places. */
export const aPiece = (good: Good, price: bigint) =>
  ((Number(GOODS[good].piece) * Number(price)) / Number(WHOLE)).toFixed(2);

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

/** The tide alone at a tick: where the price stands when nobody has sold. */
export function tideAt(market: Market, tick: number): bigint {
  return tide(market, tick);
}

/** The price at a tick, in hundredths of a percent of par. */
export function priceAt(market: Market, tick: number): bigint {
  return (tide(market, tick) * (WHOLE - pressureAt(market, tick))) / WHOLE;
}

/** The price a sale of this much of a good goes at: the middle of before and after. */
export function salePrice(
  market: Market,
  good: Good,
  tick: number,
  amount: bigint,
  purse: bigint,
): bigint {
  const before = pressureAt(market, tick);
  const pressed = before + (amount * GOODS[good].pressure) / purse;
  const after = pressed < MAX_PRESSURE_BPS ? pressed : MAX_PRESSURE_BPS;
  return (tide(market, tick) * (WHOLE - (before + after) / 2n)) / WHOLE;
}
