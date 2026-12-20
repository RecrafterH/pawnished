import {
  FLASK_FAR,
  SHADE_TICKS,
  SLOTS_PER_SECOND,
  TICK_SLOTS,
  TOKEN_PERCENT,
  TOWN_WARE_PRICE,
  type Potion,
  Ware,
  WARE_CARRY,
  WARE_PERCENT,
} from "./generated";

const SHADE_SECONDS = (SHADE_TICKS * Number(TICK_SLOTS)) / Number(SLOTS_PER_SECOND);

/** What a ware costs, as a share of the room's purse in percent, and how many a hero carries. */
export const WARE_PRICES = (JSON.parse(WARE_PERCENT) as number[]).map(BigInt);
export const WARE_LIMITS = JSON.parse(WARE_CARRY) as number[];
/** What the Merchant in town takes for each ware, to put in the bag before a run. */
export const TOWN_WARE_PRICES = (JSON.parse(TOWN_WARE_PRICE) as number[]).map(BigInt);

/** One thing off the Merchant's shelf in town: a potion or a ware. */
export type Stock = { potion: Potion; ware?: undefined } | { ware: Ware; potion?: undefined };

/**
 * What the Merchant sells down below, in the order of `Ware`. A flask and a
 * draught have a key that uses them; a writ and a token work by themselves.
 */
export const WARES: { ware: Ware; name: string; file: string; does: string; key?: string }[] = [
  {
    ware: Ware.Flask,
    name: "Fire flask",
    file: "flask",
    does: `Thrown up to ${FLASK_FAR} tiles. Burns the first monster in its way and singes all around it.`,
    key: "r",
  },
  {
    ware: Ware.Shade,
    name: "Shade draught",
    file: "shade",
    does: `No monster notices you for ${SHADE_SECONDS} seconds, or until you strike.`,
    key: "v",
  },
  {
    ware: Ware.Writ,
    name: "Writ of Reprieve",
    file: "writ",
    does: "The blow that would fell you leaves you a heart, once. Not against the Usurer.",
  },
  {
    ware: Ware.Token,
    name: "Tollkeeper's Token",
    file: "token",
    does: `${TOKEN_PERCENT}% off the toll at the gate.`,
  },
];
