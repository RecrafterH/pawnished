import {
  AccountRole,
  fetchEncodedAccounts,
  getAddressEncoder,
  getProgramDerivedAddress,
  getU8Encoder,
  type Address,
  type Instruction,
  type Rpc,
  type SolanaRpcApi,
} from "@solana/kit";
import {
  BLADE_A_RUN,
  BLADE_CHARGES,
  BLADE_PRICE,
  BOLT_FAR,
  CROSSBOW_A_RUN,
  CROSSBOW_CHARGES,
  fetchAllMaybeCharges,
  fetchAllMaybeStub,
  findChargesPda,
  findStubPda,
  Gear,
  GLOW_TILES,
  H_E_L_L_E_R as HELLER,
  HAMMER_A_RUN,
  HAMMER_CHARGES,
  HAMMER_SLOW_PERCENT,
  LASH_A_RUN,
  LASH_CHARGES,
  LASH_FAR,
  LASH_PRICE,
  PAWNISHED_PROGRAM_ADDRESS,
  PIKE_A_RUN,
  PIKE_CHARGES,
  PIKE_FAR,
  RING_PERCENT,
  STUB_HOLD_SLOTS,
  TICKET_SEED,
} from "../generated";
import { each } from "./solana";

export const TOKEN_2022 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb" as Address;
/** What a stub names as its wearer before anyone has worn the ticket. */
export const NOBODY = "11111111111111111111111111111111" as Address;

/** Where a hero wears a thing: on the hand or the belt, as a pet at their heels, or as an arm beside their own weapon. */
export type Slot = 0 | 1 | 2;

/** How rare a thing is. A trophy is gold: it is only ever taken from a dungeon's master. */
export type Rarity = "common" | "rare" | "epic" | "gold";

/** Where the things that are not trophies come from. */
const CHEST = "From a chest, in any dungeon.";

/**
 * What can be found in a run and carried out, as its pawn ticket names it.
 * An arm also says what one use of it is called, and how many of them a
 * hero takes into one run.
 */
export const GEAR: Record<
  Exclude<Gear, Gear.None>,
  {
    name: string;
    file: string;
    does: string;
    /** The same in a few words, for a card. */
    brief: string;
    from: string;
    rarity: Rarity;
    slot?: Slot;
    arm?: { use: string; holds: number; aRun: number };
  }
> = {
  [Gear.Hammer]: {
    name: "The Mintmaster's Hammer",
    file: "ticket_hammer",
    does: `A slam on T throws back and holds what stands around you, and what it fells leaves its loot twice. ${HAMMER_A_RUN} slams in it, and you walk ${HAMMER_SLOW_PERCENT}% slower while one is left.`,
    brief: "A slam that throws back",
    from: "From the Mintmaster, under the Old Mint.",
    rarity: "gold",
    slot: 2,
    arm: { use: "slam", holds: HAMMER_CHARGES, aRun: HAMMER_A_RUN },
  },
  [Gear.Ring]: {
    name: "Ring of Greed",
    file: "ticket_ring",
    does: `Kills leave ${RING_PERCENT}% more loot, and monsters notice you from ${GLOW_TILES} tiles further off.`,
    brief: `Kills leave ${RING_PERCENT}% more loot`,
    from: CHEST,
    rarity: "common",
    slot: 0,
  },
  [Gear.Purse]: {
    name: "Muffled Purse",
    file: "ticket_muffled",
    does: `Monsters notice you ${GLOW_TILES} tiles later.`,
    brief: "Monsters notice you later",
    from: CHEST,
    rarity: "common",
    slot: 0,
  },
  [Gear.Hound]: {
    name: "Hound",
    file: "ticket_hound",
    does: "Growls when another hero is near.",
    brief: "Growls near heroes",
    from: CHEST,
    rarity: "rare",
    slot: 1,
  },
  [Gear.Fang]: {
    name: "The Alpha's Fang",
    file: "ticket_fang",
    does: "A trophy. Whoever holds it brought the Alpha down.",
    brief: "Trophy of the Alpha",
    from: "From the Alpha, in Blackwood.",
    rarity: "gold",
  },
  [Gear.Scale]: {
    name: "The Dragon's Scale",
    file: "ticket_scale",
    does: "A trophy. Whoever holds it brought the Dragon down.",
    brief: "Trophy of the Dragon",
    from: "From the Dragon, on his hoard.",
    rarity: "gold",
  },
  [Gear.Ferret]: {
    name: "Ferret",
    file: "ticket_ferret",
    does: "Runs to a shut chest close by and waits beside it.",
    brief: "Finds chests",
    from: CHEST,
    rarity: "rare",
    slot: 1,
  },
  [Gear.Crossbow]: {
    name: "Crossbow",
    file: "ticket_crossbow",
    does: `A bolt on T flies ${BOLT_FAR} tiles and hits the first thing in its way hard. ${CROSSBOW_A_RUN} bolts a run, until it is spent.`,
    brief: `A bolt that flies ${BOLT_FAR} tiles`,
    from: CHEST,
    rarity: "epic",
    slot: 2,
    arm: { use: "bolt", holds: CROSSBOW_CHARGES, aRun: CROSSBOW_A_RUN },
  },
  [Gear.Pike]: {
    name: "Pike",
    file: "ticket_spear",
    does: `A thrust on T reaches ${PIKE_FAR} tiles and throws a monster back. ${PIKE_A_RUN} thrusts a run, until it is spent.`,
    brief: "A thrust that throws back",
    from: CHEST,
    rarity: "epic",
    slot: 2,
    arm: { use: "thrust", holds: PIKE_CHARGES, aRun: PIKE_A_RUN },
  },
  [Gear.Lash]: {
    name: "The Usurer's Lash",
    file: "ticket_lash",
    does: `A crack on T reaches ${LASH_FAR} tiles, drags a monster closer and shakes loot out of it. ${LASH_A_RUN} cracks a run, and each adds ${LASH_PRICE / HELLER} HELLER to what you owe.`,
    brief: "Drags in, shakes loot out",
    from: "From the Alpha in Blackwood, and now and then from a chest.",
    rarity: "rare",
    slot: 2,
    arm: { use: "crack", holds: LASH_CHARGES, aRun: LASH_A_RUN },
  },
  [Gear.Blade]: {
    name: "Brimstone Blade",
    file: "ticket_brimstone",
    does: `Your own blows hit harder. ${BLADE_A_RUN} blows a run, and each adds ${BLADE_PRICE / HELLER} HELLER to what you owe.`,
    brief: "Harder blows, on credit",
    from: "From the Dragon, on his hoard.",
    rarity: "epic",
    slot: 2,
    arm: { use: "blow", holds: BLADE_CHARGES, aRun: BLADE_A_RUN },
  },
};

/**
 * How worn an arm is: what is left in it in words, how many runs that
 * still lasts, and how many a whole one lasts. Nothing for what is no arm.
 */
export function wear(gear: Ticket["gear"], left?: number) {
  const { arm } = GEAR[gear];
  if (!arm || left === undefined) return undefined;
  const says = left === 0 ? "Spent" : `${left} of ${arm.holds} ${arm.use}s left`;
  return { says, runs: Math.ceil(left / arm.aRun), whole: Math.ceil(arm.holds / arm.aRun) };
}

/**
 * The rule every arm wears down by: each run takes its share out of it at
 * the door, whether it is used down there or not. Nothing for what is no arm.
 */
export function wearsDown(gear: Ticket["gear"]): string | undefined {
  const { arm } = GEAR[gear];
  return arm && `Loses ${arm.aRun} of its ${arm.use}s each run it goes down, used or not.`;
}

/** How far an arm reaches ahead, in tiles. The hammer and the blade are not aimed. */
export const ARM_FAR: Partial<Record<Gear, number>> = {
  [Gear.Crossbow]: BOLT_FAR,
  [Gear.Pike]: PIKE_FAR,
  [Gear.Lash]: LASH_FAR,
};

/**
 * A pawn ticket in a wallet: what it is for, the wallet's token account for
 * it, and the stub the program keeps of it, which names its last wearer.
 */
export type Ticket = {
  gear: Exclude<Gear, Gear.None>;
  mint: Address;
  held: Address;
  stub: Address;
  wearer: Address;
  /** Whether a hero in another run still wears it, so nobody else can yet. */
  worn: boolean;
  /** For an arm: the record of what is left in it, and how much that is. */
  charges?: { record: Address; left: number };
};

/** Where the pawn ticket for a find is minted. Its address alone says what it is. */
export async function ticketMint(gear: Gear, run: Address, finder: Address): Promise<Address> {
  const address = getAddressEncoder();
  const [mint] = await getProgramDerivedAddress({
    programAddress: PAWNISHED_PROGRAM_ADDRESS,
    seeds: [TICKET_SEED, getU8Encoder().encode(gear), address.encode(run), address.encode(finder)],
  });
  return mint;
}

type Held = { mint: Address; tokenAmount: { amount: string; decimals: number } };

/**
 * A wallet's pawn tickets: the ones it holds, and the kinds it held once
 * and has sold or scrapped since.
 */
export type Tickets = { held: Ticket[]; once: Ticket["gear"][] };

/** What is left in each of these arms, by the record of its charges. */
export async function leftIn(rpc: Rpc<SolanaRpcApi>, records: Address[]) {
  const read = await each(records, (some) =>
    fetchAllMaybeCharges(rpc, some, { commitment: "confirmed" }),
  );
  return new Map(read.map((charges) => [charges.address, charges.exists ? charges.data.left : 0]));
}

/**
 * The pawn tickets of a wallet. A token only counts as one if the program
 * keeps a stub of its mint, so nothing that merely calls itself a ticket is
 * shown. The wallet's emptied token accounts say what it held once.
 */
export async function ticketsOf(rpc: Rpc<SolanaRpcApi>, wallet: Address): Promise<Tickets> {
  const { value: accounts } = await rpc
    .getTokenAccountsByOwner(
      wallet,
      { programId: TOKEN_2022 },
      { encoding: "jsonParsed", commitment: "confirmed" },
    )
    .send();
  const single = accounts.flatMap(({ pubkey, account }) => {
    const token = (account.data as { parsed?: { info?: Held } }).parsed?.info;
    const amount = token?.tokenAmount.amount;
    return token && (amount === "1" || amount === "0") && token.tokenAmount.decimals === 0
      ? [{ held: pubkey, mint: token.mint, gone: amount === "0" }]
      : [];
  });
  if (single.length === 0) return { held: [], once: [] };

  const places = await Promise.all(single.map(({ mint }) => findStubPda({ mint })));
  const stubs = await each(
    places.map(([stub]) => stub),
    (some) => fetchAllMaybeStub(rpc, some, { commitment: "confirmed" }),
  );
  const all = single.flatMap((token, i) => {
    const stub = stubs[i];
    return stub.exists && stub.data.gear !== Gear.None ? [{ ...token, stub }] : [];
  });
  const once = all.filter(({ gone }) => gone).map(({ stub }) => stub.data.gear as Ticket["gear"]);
  const kept = all.filter(({ gone }) => !gone);
  // A ticket is its last wearer's until their run is paid out, or a day is over.
  const [wearers, slot] = await Promise.all([
    each(
      kept.map(({ stub }) => stub.data.wearer),
      (some) => fetchEncodedAccounts(rpc, some, { commitment: "confirmed" }),
    ),
    rpc.getSlot({ commitment: "confirmed" }).send(),
  ]);
  const arms = await Promise.all(
    kept.map(({ mint, stub }) =>
      GEAR[stub.data.gear as Ticket["gear"]].slot === 2
        ? findChargesPda({ mint }).then(([record]) => record)
        : undefined,
    ),
  );
  const left = await leftIn(
    rpc,
    arms.filter((record) => record !== undefined),
  );
  const held = kept.map(({ held, mint, stub }, i) => ({
    charges: arms[i] && { record: arms[i], left: left.get(arms[i]) ?? 0 },
    gear: stub.data.gear as Ticket["gear"],
    mint,
    held,
    stub: stub.address,
    wearer: stub.data.wearer,
    worn:
      stub.data.wearer !== NOBODY &&
      wearers[i].exists &&
      slot <= stub.data.wornAtSlot + STUB_HOLD_SLOTS,
  }));
  return { held, once };
}

/**
 * The arm a wallet's hero wears in a run, as it is named where what they
 * took of it goes back in: its stub, then the record of its charges.
 * Nothing if they brought none.
 */
export async function armWornBy(rpc: Rpc<SolanaRpcApi>, wallet: Address, player: Address) {
  const { held } = await ticketsOf(rpc, wallet);
  const arm = held.find((ticket) => ticket.charges && ticket.wearer === player);
  if (!arm?.charges) return [];
  return [
    { address: arm.stub, role: AccountRole.READONLY },
    { address: arm.charges.record, role: AccountRole.WRITABLE },
  ];
}

/**
 * Adds what the program asks for with each ticket a wallet shows at the door
 * to the instruction that opens it: the wallet's token account, the ticket's
 * stub and the player account of its last wearer, and for an arm the record
 * of its charges.
 */
export function showing<T extends Instruction>(instruction: T, worn: Ticket[]): T {
  const shown = worn.flatMap(({ held, stub, wearer, charges }) => [
    { address: held, role: AccountRole.READONLY },
    { address: stub, role: AccountRole.WRITABLE },
    { address: wearer, role: AccountRole.READONLY },
    ...(charges ? [{ address: charges.record, role: AccountRole.WRITABLE }] : []),
  ]);
  return { ...instruction, accounts: [...(instruction.accounts ?? []), ...shown] };
}
