import {
  fetchEncodedAccount,
  getAddressEncoder,
  getProgramDerivedAddress,
  isSome,
  unwrapOption,
  type Address,
  type GetAccountInfoApi,
  type Instruction,
  type Rpc,
  type TransactionSigner,
} from "@solana/kit";
import {
  ASKED_SEED,
  decodeErrand,
  Dungeon,
  ERRAND_FLIERS,
  ERRAND_KILLS,
  ERRAND_PLATE_PERCENT,
  ERRAND_REFUND_PERCENT,
  LOAN_PURSES,
  type PlayerState,
  ERRAND_SEED,
  Gear,
  LONG_ERRAND_FLIERS,
  LONG_ERRAND_KILLS,
  RoomSize,
  type Run,
  getOpenErrandInstructionAsync,
  getSealErrandInstructionAsync,
  getSendErrandInstructionAsync,
  getTakeErrandInstruction,
  Job,
  PAWNISHED_PROGRAM_ADDRESS,
  fetchMaybeAsked,
} from "../generated";
import { SIGNED_IN_ONLY } from "./endpoints";
import { GEAR } from "./gear";
import { coins } from "./heller";
import { DUNGEONS } from "./lobbies";
import { Rollup } from "./rollup";

/** What each errand is called on its slip. */
export const JOB_NAMES: Record<Job, string> = {
  [Job.Slayer]: "The Slayer",
  [Job.Kingslayer]: "The Kingslayer",
  [Job.Fowler]: "The Fowler",
  [Job.Locksmith]: "The Locksmith",
  [Job.HalfAgain]: "The Profiteer",
  [Job.DeepInDebt]: "The Gambler",
  [Job.Smith]: "The Smith",
  [Job.Armed]: "The Armourer",
  [Job.Rival]: "The Rival",
};

/** What flies in each dungeon. */
const FLIERS: Record<Dungeon, string> = {
  [Dungeon.OldMint]: "Pinchbats",
  [Dungeon.Blackwood]: "Wisps",
  [Dungeon.Hoard]: "Wyrmlings",
};

const long = (room: RoomSize) => room === RoomSize.Squad || room === RoomSize.Full;
const killsAsked = (room: RoomSize) => (long(room) ? LONG_ERRAND_KILLS : ERRAND_KILLS);
const fliersAsked = (room: RoomSize) => (long(room) ? LONG_ERRAND_FLIERS : ERRAND_FLIERS);
/** Both chests of a small map, and fewer than half where more are after them. */
const chestsAsked = (room: RoomSize) => (room === RoomSize.Full ? 3 : 2);

/** The most an errand pays back of the toll in this run. */
export function refundCap({ purse }: Run): bigint {
  return (purse * BigInt(ERRAND_REFUND_PERCENT)) / 100n;
}

/**
 * How far a hero has come with an errand that is counted, and whether what
 * any errand asks down there is done. The walk out is still owed, and half
 * again the stake is only known at the gate.
 */
export function deedsFor(
  job: Job,
  { room, purse }: Run,
  { deeds, borrowed, find }: PlayerState,
): { have?: number; need?: number; done: boolean } {
  const counted = (have: number, need: number) => ({ have, need, done: have >= need });
  switch (job) {
    case Job.Slayer:
      return counted(deeds.kills, killsAsked(room));
    case Job.Fowler:
      return counted(deeds.fliers, fliersAsked(room));
    case Job.Locksmith:
      return counted(deeds.chests, chestsAsked(room));
    case Job.Kingslayer:
      return { done: deeds.master };
    case Job.HalfAgain:
      return { done: false };
    case Job.DeepInDebt:
      return { done: borrowed >= LOAN_PURSES * purse };
    case Job.Smith:
      return { done: deeds.plate * 100n >= purse * BigInt(ERRAND_PLATE_PERCENT) };
    case Job.Armed:
      return { done: find !== Gear.None && !!GEAR[find].arm };
    case Job.Rival:
      return { done: deeds.rivals > 0 };
  }
}

/**
 * What the Usurer asks, in his words, for a run in this room and dungeon
 * and with this purse. The numbers are the program's own.
 */
export function asks(job: Job, { room, dungeon, purse }: Run): string {
  const chests = chestsAsked(room) === 2 ? "two chests" : "three chests";
  const lines: Record<Job, string> = {
    [Job.Slayer]: `Kill ${killsAsked(room)} of what lives down there`,
    [Job.Kingslayer]: `Strike ${DUNGEONS[dungeon].master} down yourself`,
    [Job.Fowler]: `Kill ${fliersAsked(room)} ${FLIERS[dungeon]}`,
    [Job.Locksmith]: `Open ${chests}`,
    [Job.HalfAgain]: "Come home with half again what you staked",
    [Job.DeepInDebt]: "Borrow all I lend",
    [Job.Smith]: `Sell the Merchant plate for ${coins((purse * ERRAND_PLATE_PERCENT) / 100n)} HELLER`,
    [Job.Armed]: "Find an arm down there and carry it out",
    [Job.Rival]: "Strike another debtor down",
  };
  // Whoever comes home with more has walked out already.
  const out = job === Job.HalfAgain || job === Job.Armed ? "" : ", and walk out through the gate";
  return `${lines[job]}${out}.`;
}

/** Where the note of what a wallet was last asked is kept. */
async function askedOf(wallet: Address): Promise<Address> {
  const [asked] = await getProgramDerivedAddress({
    programAddress: PAWNISHED_PROGRAM_ADDRESS,
    seeds: [ASKED_SEED, getAddressEncoder().encode(wallet)],
  });
  return asked;
}

/** Where the errand of a wallet in a run is kept. */
export async function errandOf(run: Address, wallet: Address): Promise<Address> {
  const address = getAddressEncoder();
  const [errand] = await getProgramDerivedAddress({
    programAddress: PAWNISHED_PROGRAM_ADDRESS,
    seeds: [ERRAND_SEED, address.encode(run), address.encode(wallet)],
  });
  return errand;
}

/**
 * What is named after the payout's own accounts to have an errand paid and
 * closed with it: the errand, and the note its job is written on.
 */
export const paidWith = async (errand: Address, wallet: Address): Promise<Address[]> => [
  errand,
  await askedOf(wallet),
];

/**
 * What came of the errand of a run, as the payout wrote it on the wallet's
 * note: what it paid back of the toll, nothing if it was left undone. No
 * answer if the payout never counted it, because it was not opened in time.
 */
export async function paidBack(
  solana: Rpc<GetAccountInfoApi>,
  run: Address,
  wallet: Address,
): Promise<bigint | undefined> {
  const note = await fetchMaybeAsked(solana, await askedOf(wallet), { commitment: "confirmed" });
  return note.exists && note.data.run === run ? note.data.back : undefined;
}

/** In the lobby: takes an errand and sends it to the private rollup. */
export async function takeErrand(
  payer: TransactionSigner,
  run: Address,
  player: Address,
  wallet: Address,
): Promise<Instruction[]> {
  const [errand, asked] = await Promise.all([errandOf(run, wallet), askedOf(wallet)]);
  return [
    getTakeErrandInstruction({ payer, run, player, errand, asked }),
    await getSendErrandInstructionAsync({ payer, errand }),
  ];
}

/** On the private rollup: shuts the errand to all but its reader and has its job drawn. */
export const sealErrand = (payer: TransactionSigner, errand: Address) =>
  getSealErrandInstructionAsync({ payer, errand });

/** On the private rollup: opens the errand and sends it back to Solana. */
export const openErrand = (payer: TransactionSigner, errand: Address) =>
  getOpenErrandInstructionAsync({ payer, errand });

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
/** How long the private rollup and the oracle are given to seal and deal an errand. */
const DEAL_MS = 60_000;
/** How long an opened errand is given to reach Solana before the player is paid without it. */
const HOME_MS = 20_000;

/**
 * A player's errand for one run, followed on the private rollup with the
 * key that plays their hero: the only one it is shown to. An errand is a
 * bonus, so whatever goes wrong here is left at that and the run goes on.
 */
export class Sealed {
  /** What the Usurer asked, once it has been dealt and read. */
  job?: Job;
  private rollup?: Promise<Rollup>;

  constructor(
    readonly address: Address,
    private readonly key: TransactionSigner,
  ) {}

  private connect(): Promise<Rollup> {
    return (this.rollup ??= Rollup.open(SIGNED_IN_ONLY, this.key));
  }

  /** Has the errand sealed and its job drawn, and reads it. */
  async read(): Promise<void> {
    try {
      const rollup = await this.connect();
      let asked = false;
      for (const until = Date.now() + DEAL_MS; Date.now() < until; await sleep(500)) {
        const account = await rollup.fetch(this.address);
        if (!account.exists || account.programAddress !== PAWNISHED_PROGRAM_ADDRESS) continue;
        const { job, sealedAt } = decodeErrand(account).data;
        if (isSome(job)) {
          this.job = job.value;
          return;
        }
        if (isSome(sealedAt) || asked) continue;
        asked = true;
        // Anyone may seal it, so a no means someone already has.
        await rollup.send(await sealErrand(this.key, this.address)).catch(() => {});
      }
    } catch (error) {
      console.warn("no errand this run:", error);
    }
  }

  /** Opens the errand and says whether it has reached Solana, where the payout reads it. */
  async open(solana: Rpc<GetAccountInfoApi>): Promise<boolean> {
    try {
      const rollup = await this.connect();
      // A no means it is open already and on its way.
      await rollup.send(await openErrand(this.key, this.address)).catch(() => {});
      for (const until = Date.now() + HOME_MS; Date.now() < until; await sleep(1000)) {
        const account = await fetchEncodedAccount(solana, this.address, {
          commitment: "confirmed",
        });
        if (!account.exists) return false;
        if (account.programAddress !== PAWNISHED_PROGRAM_ADDRESS) continue;
        this.job ??= unwrapOption(decodeErrand(account).data.job) ?? undefined;
        return true;
      }
    } catch (error) {
      console.warn("the errand stays sealed:", error);
    }
    return false;
  }

  close(): void {
    void this.rollup?.then((rollup) => rollup.close()).catch(() => {});
  }
}
