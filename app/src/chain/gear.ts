import {
  AccountRole,
  getAddressEncoder,
  getProgramDerivedAddress,
  getU8Encoder,
  type Address,
  type Instruction,
  type Rpc,
  type SolanaRpcApi,
} from "@solana/kit";
import {
  Gear,
  GLOW_TILES,
  PAWNISHED_PROGRAM_ADDRESS,
  RING_PERCENT,
  TICKET_SEED,
} from "../generated";

const TOKEN_2022 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb" as Address;

/** Where a hero wears a thing: on the hand or the belt, or as a pet at their heels. */
export type Slot = 0 | 1;

/** What can be found in a run and carried out, as its pawn ticket names it. */
export const GEAR: Record<
  Exclude<Gear, Gear.None>,
  { name: string; file: string; does: string; slot?: Slot }
> = {
  [Gear.Hammer]: {
    name: "The Mintmaster's Hammer",
    file: "ticket_hammer",
    does: "A trophy. Whoever holds it struck him down.",
  },
  [Gear.Ring]: {
    name: "Ring of Greed",
    file: "ticket_ring",
    does: `Kills leave ${RING_PERCENT}% more dust, and monsters notice you from ${GLOW_TILES} tiles further off.`,
    slot: 0,
  },
  [Gear.Purse]: {
    name: "Muffled Purse",
    file: "ticket_muffled",
    does: `Monsters notice you ${GLOW_TILES} tiles later.`,
    slot: 0,
  },
  [Gear.Hound]: {
    name: "Hound",
    file: "ticket_hound",
    does: "Growls when another hero is near.",
    slot: 1,
  },
  [Gear.Ferret]: {
    name: "Ferret",
    file: "ticket_ferret",
    does: "Points to the nearest shut chest.",
    slot: 1,
  },
};

/** A pawn ticket in a wallet: what it is for, and the find its address is made of. */
export type Ticket = {
  gear: Exclude<Gear, Gear.None>;
  run: Address;
  finder: Address;
  mint: Address;
  held: Address;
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

type Parsed<T> = { data: { parsed: { info: T } } | unknown };
type Held = { mint: Address; tokenAmount: { amount: string; decimals: number } };
type Minted = {
  extensions?: {
    extension: string;
    state: { name?: string; additionalMetadata?: [string, string][] };
  }[];
};

const info = <T>(account: Parsed<T> | null): T | undefined =>
  (account?.data as { parsed?: { info: T } } | undefined)?.parsed?.info;

/**
 * The pawn tickets a wallet holds. A token only counts as one if its mint
 * sits at the address the program gives the find it names, so nothing that
 * merely calls itself a ticket is shown.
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
    const token = info<Held>(account);
    return token?.tokenAmount.amount === "1" && token.tokenAmount.decimals === 0
      ? [{ held: pubkey, mint: token.mint }]
      : [];
  });
  if (single.length === 0) return [];
  const { value: mints } = await rpc
    .getMultipleAccounts(
      single.map(({ mint }) => mint),
      { encoding: "jsonParsed", commitment: "confirmed" },
    )
    .send();
  const tickets = await Promise.all(
    single.map(async ({ held, mint }, i) => {
      const written = info<Minted>(mints[i])?.extensions?.find(
        (e) => e.extension === "tokenMetadata",
      )?.state;
      const said = new Map(written?.additionalMetadata);
      const [run, finder] = [
        said.get("run") as Address | undefined,
        said.get("found by") as Address | undefined,
      ];
      const gear = (Object.keys(GEAR).map(Number) as Ticket["gear"][]).find(
        (g) => GEAR[g].name === written?.name,
      );
      if (!gear || !run || !finder) return undefined;
      const real = await ticketMint(gear, run, finder).catch(() => undefined);
      return real === mint ? { gear, run, finder, mint, held } : undefined;
    }),
  );
  return tickets.filter((ticket) => ticket !== undefined);
}

/** Adds the token accounts of the tickets a wallet shows at the door to the instruction that opens it. */
export function showing<T extends Instruction>(instruction: T, worn: Ticket[]): T {
  const held = worn.map(({ held }) => ({ address: held, role: AccountRole.READONLY }));
  return { ...instruction, accounts: [...(instruction.accounts ?? []), ...held] };
}
