import {
  fetchEncodedAccounts,
  getAddressEncoder,
  getProgramDerivedAddress,
  getU8Encoder,
  type Address,
  type Instruction,
  type TransactionSigner,
} from "@solana/kit";
import {
  CONTRACT_SEED,
  CUT_PERCENT,
  decodeContract,
  getMintTicketInstructionAsync,
  HERO_DEBTS,
  PAWNISHED_PROGRAM_ADDRESS,
  Gear,
  type Hero,
  type PlayerState,
} from "../generated";
import { ticketMint } from "./gear";

/** What a contract names as its run while no pawn ticket waits on it. */
const NO_RUN = "11111111111111111111111111111111";

/** What each debtor owes the Usurer on their contract, in the order of `Hero`. */
const DEBTS = (JSON.parse(HERO_DEBTS) as number[]).map(BigInt);

/**
 * How one of a wallet's debtors stands with the Usurer. His book on them is
 * `opened` the first time the wallet goes down with them.
 */
export type Standing = {
  debt: bigint;
  repaid: bigint;
  opened: boolean;
  /** A pawn ticket they earned that is still to be written out: what for, and from which run. */
  ticket?: { gear: Gear; run: Address };
};

/** What is left to pay before the debtor is redeemed. */
export const owing = ({ debt, repaid }: Standing): bigint => (debt > repaid ? debt - repaid : 0n);

/** Where a wallet's contract with the Usurer for one of its debtors is kept. */
export async function contractOf(wallet: Address, hero: Hero): Promise<Address> {
  const [address] = await getProgramDerivedAddress({
    programAddress: PAWNISHED_PROGRAM_ADDRESS,
    seeds: [CONTRACT_SEED, getAddressEncoder().encode(wallet), getU8Encoder().encode(hero)],
  });
  return address;
}

/** How all of a wallet's debtors stand, in the order of `Hero`. */
export async function standings(
  rpc: Parameters<typeof fetchEncodedAccounts>[0],
  wallet: Address,
): Promise<Standing[]> {
  const addresses = await Promise.all(DEBTS.map((_, hero) => contractOf(wallet, hero)));
  const contracts = await fetchEncodedAccounts(rpc, addresses, { commitment: "confirmed" });
  return contracts.map((contract, hero) => {
    const kept = contract.exists ? decodeContract(contract).data : undefined;
    return {
      debt: DEBTS[hero],
      repaid: kept?.repaid ?? 0n,
      opened: contract.exists,
      ticket:
        kept && kept.ticketRun !== NO_RUN
          ? { gear: kept.ticketGear, run: kept.ticketRun }
          : undefined,
    };
  });
}

/** The Usurer's cut of what a run pays a debtor above the purse it cost them. */
export function cutOf(standing: Standing, paid: bigint, purse: bigint): bigint {
  const cut = paid > purse ? ((paid - purse) * CUT_PERCENT) / 100n : 0n;
  const left = owing(standing);
  return cut < left ? cut : left;
}

/** Whether a hero has earned a pawn ticket: only what they get out with is theirs. */
export const earnedTicket = (player: PlayerState): boolean =>
  player.find !== Gear.None && player.leftAtSlot > 0n;

/**
 * Writes out the pawn ticket that waits on a debtor's contract once their
 * run is paid out. `payer` pays for it; returns its mint too.
 */
export async function writeTicket(
  payer: TransactionSigner,
  wallet: Address,
  hero: Hero,
  { gear, run }: NonNullable<Standing["ticket"]>,
): Promise<{ mint: Address; instruction: Instruction }> {
  const [mint, contract] = await Promise.all([
    ticketMint(gear, run, wallet),
    contractOf(wallet, hero),
  ]);
  const instruction = await getMintTicketInstructionAsync({ payer, contract, wallet, mint });
  return { mint, instruction };
}
