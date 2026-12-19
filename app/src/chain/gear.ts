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
  BOLT_FAR,
  CROSSBOW_A_RUN,
  fetchAllMaybeCharges,
  fetchAllMaybeStub,
  findChargesPda,
  findStubPda,
  Gear,
  GLOW_TILES,
  PAWNISHED_PROGRAM_ADDRESS,
  PIKE_A_RUN,
  PIKE_FAR,
  RING_PERCENT,
  STUB_HOLD_SLOTS,
  TICKET_SEED,
} from "../generated";

export const TOKEN_2022 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb" as Address;
/** What a stub names as its wearer before anyone has worn the ticket. */
export const NOBODY = "11111111111111111111111111111111" as Address;

/** Where a hero wears a thing: on the hand or the belt, as a pet at their heels, or as an arm beside their own weapon. */
export type Slot = 0 | 1 | 2;

/** How rare a thing is. A trophy is gold: it is only ever taken from a dungeon's master. */
export type Rarity = "common" | "rare" | "epic" | "gold";

/** Where the things that are not trophies come from. */
const CHEST = "From a chest, in any dungeon.";

/** What can be found in a run and carried out, as its pawn ticket names it. */
export const GEAR: Record<
  Exclude<Gear, Gear.None>,
  { name: string; file: string; does: string; from: string; rarity: Rarity; slot?: Slot }
> = {
  [Gear.Hammer]: {
    name: "The Mintmaster's Hammer",
    file: "ticket_hammer",
    does: "A trophy. Whoever holds it struck him down.",
    from: "From the Mintmaster, under the Old Mint.",
    rarity: "gold",
  },
  [Gear.Ring]: {
    name: "Ring of Greed",
    file: "ticket_ring",
    does: `Kills leave ${RING_PERCENT}% more dust, and monsters notice you from ${GLOW_TILES} tiles further off.`,
    from: CHEST,
    rarity: "common",
    slot: 0,
  },
  [Gear.Purse]: {
    name: "Muffled Purse",
    file: "ticket_muffled",
    does: `Monsters notice you ${GLOW_TILES} tiles later.`,
    from: CHEST,
    rarity: "common",
    slot: 0,
  },
  [Gear.Hound]: {
    name: "Hound",
    file: "ticket_hound",
    does: "Growls when another hero is near.",
    from: CHEST,
    rarity: "rare",
    slot: 1,
  },
  [Gear.Fang]: {
    name: "The Alpha's Fang",
    file: "ticket_fang",
    does: "A trophy. Whoever holds it brought the Alpha down.",
    from: "From the Alpha, in Blackwood.",
    rarity: "gold",
  },
  [Gear.Scale]: {
    name: "The Dragon's Scale",
    file: "ticket_scale",
    does: "A trophy. Whoever holds it brought the Dragon down.",
    from: "From the Dragon, on his hoard.",
    rarity: "gold",
  },
  [Gear.Ferret]: {
    name: "Ferret",
    file: "ticket_ferret",
    does: "Points to the nearest shut chest.",
    from: CHEST,
    rarity: "rare",
    slot: 1,
  },
  [Gear.Crossbow]: {
    name: "Crossbow",
    file: "ticket_crossbow",
    does: `A bolt on F flies ${BOLT_FAR} tiles and hits the first thing in its way hard. ${CROSSBOW_A_RUN} bolts a run, until it is spent.`,
    from: CHEST,
    rarity: "epic",
    slot: 2,
  },
  [Gear.Pike]: {
    name: "Pike",
    file: "ticket_spear",
    does: `A thrust on F reaches ${PIKE_FAR} tiles and throws a monster back. ${PIKE_A_RUN} thrusts a run, until it is spent.`,
    from: CHEST,
    rarity: "epic",
    slot: 2,
  },
};

/** How far an arm reaches, in tiles. */
export const ARM_FAR: Partial<Record<Gear, number>> = {
  [Gear.Crossbow]: BOLT_FAR,
  [Gear.Pike]: PIKE_FAR,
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
 * The pawn tickets a wallet holds. A token only counts as one if the program
 * keeps a stub of its mint, so nothing that merely calls itself a ticket is
 * shown.
 */
export async function ticketsOf(rpc: Rpc<SolanaRpcApi>, wallet: Address): Promise<Ticket[]> {
  const { value: accounts } = await rpc
    .getTokenAccountsByOwner(
      wallet,
      { programId: TOKEN_2022 },
      { encoding: "jsonParsed", commitment: "confirmed" },
    )
    .send();
  const single = accounts.flatMap(({ pubkey, account }) => {
    const token = (account.data as { parsed?: { info?: Held } }).parsed?.info;
    return token?.tokenAmount.amount === "1" && token.tokenAmount.decimals === 0
      ? [{ held: pubkey, mint: token.mint }]
      : [];
  });
  if (single.length === 0) return [];

  const places = await Promise.all(single.map(({ mint }) => findStubPda({ mint })));
  const stubs = await fetchAllMaybeStub(
    rpc,
    places.map(([stub]) => stub),
    { commitment: "confirmed" },
  );
  const kept = single.flatMap((token, i) => {
    const stub = stubs[i];
    return stub.exists && stub.data.gear !== Gear.None ? [{ ...token, stub }] : [];
  });
  // A ticket is its last wearer's until their run is paid out, or a day is over.
  const [wearers, slot] = await Promise.all([
    fetchEncodedAccounts(
      rpc,
      kept.map(({ stub }) => stub.data.wearer),
      { commitment: "confirmed" },
    ),
    rpc.getSlot({ commitment: "confirmed" }).send(),
  ]);
  const arms = await Promise.all(
    kept.map(({ mint, stub }) =>
      ARM_FAR[stub.data.gear] ? findChargesPda({ mint }).then(([record]) => record) : undefined,
    ),
  );
  const records = arms.filter((record) => record !== undefined);
  const left = new Map(
    (await fetchAllMaybeCharges(rpc, records, { commitment: "confirmed" })).map((charges) => [
      charges.address,
      charges.exists ? charges.data.left : 0,
    ]),
  );
  return kept.map(({ held, mint, stub }, i) => ({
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
