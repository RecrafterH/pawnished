import {
  getBase58Decoder,
  parseBase64RpcAccount,
  type Account,
  type Address,
  type Base58EncodedBytes,
  type MaybeEncodedAccount,
  type Rpc,
  type SolanaRpcApi,
} from "@solana/kit";
import {
  decodeRun,
  Dungeon,
  getRunSize,
  Kind,
  LONG_OVERTIME_SECONDS,
  LONG_RUN_SECONDS,
  MASTER_HEALTH,
  OVERTIME_SECONDS,
  PAID_KILLS,
  RUN_SECONDS,
  PAWNISHED_PROGRAM_ADDRESS,
  Phase,
  RoomSize,
  RUN_DISCRIMINATOR,
  SLOTS_PER_SECOND,
  type Run,
} from "../generated";
import { KIT } from "../game/kit";

/** What Solana holds in a seat nobody has taken. */
const EMPTY_SEAT = "11111111111111111111111111111111";

/** How many players a room takes. */
export function seatsOf(room: RoomSize): number {
  return { [RoomSize.Solo]: 1, [RoomSize.Duel]: 2, [RoomSize.Squad]: 4, [RoomSize.Full]: 8 }[room];
}

/** The program's tables with one entry for each size of room. */
const [KILLS, HEALTH]: number[][] = [JSON.parse(PAID_KILLS), JSON.parse(MASTER_HEALTH)];

/** How many kills pay in full before a room's monsters have left all their dust. */
export const paidKills = (room: RoomSize): number => KILLS[room];

/** The hits the master of a room's dungeon takes. */
export const masterHealth = (room: RoomSize): number => HEALTH[room];

/** What the page calls each dungeon, and what its files are named after. */
type Place = { name: string; files: string; master: string; kind: Kind };
export const DUNGEONS: Record<Dungeon, Place> = {
  [Dungeon.OldMint]: {
    name: "The Old Mint",
    files: "old_mint",
    master: "The Mintmaster",
    kind: Kind.Mintmaster,
  },
  [Dungeon.Blackwood]: {
    name: "Blackwood",
    files: "blackwood",
    master: "The Alpha",
    kind: Kind.Alpha,
  },
  [Dungeon.Hoard]: {
    name: "The Dragon's Hoard",
    files: "dragons_hoard",
    master: "The Dragon",
    kind: Kind.Dragon,
  },
};

/** The size of map each size of room is played on. */
const SIZES = {
  [RoomSize.Solo]: "small",
  [RoomSize.Duel]: "small",
  [RoomSize.Squad]: "middle",
  [RoomSize.Full]: "large",
} as const;

/** A map as it is drawn, by the name of its files, and which of its places the gate stands in. */
export type Drawn = { name: string; gate: number };

/** The map a run is played on, once the oracle has drawn it. */
export function mapOf({ dungeon, room, layout }: Run): Drawn {
  const [name, gate] = KIT.dungeons[DUNGEONS[dungeon].files].maps[SIZES[room]][layout];
  return { name, gate };
}

/** Whether a room is one of the two large ones, which play by longer clocks. */
export const isLong = (room: RoomSize) => room === RoomSize.Squad || room === RoomSize.Full;

/** How long a run in a room lasts, in rollup slots. */
export function runSlots(room: RoomSize): number {
  return Number((isLong(room) ? LONG_RUN_SECONDS : RUN_SECONDS) * SLOTS_PER_SECOND);
}

/** How long the hounds are out after time is up, before a run ends, in slots. */
export function overtimeSlots(room: RoomSize): number {
  return Number((isLong(room) ? LONG_OVERTIME_SECONDS : OVERTIME_SECONDS) * SLOTS_PER_SECOND);
}

/** The rollup slot at which a running run began. */
export const beganAtSlot = (run: Run) =>
  Number(run.endsAtSlot) - overtimeSlots(run.room) - runSlots(run.room);

/** The wallets that sit in a room, in seat order. */
export const seated = (run: Run) => run.seats.filter((wallet) => wallet !== EMPTY_SEAT);

/**
 * Reads an account as a lobby, if it is one. Only our program can put a
 * run's mark on an account it owns, so nothing else passes for a lobby.
 */
export function asLobby(account: MaybeEncodedAccount): Run | undefined {
  const ours = account.exists && account.programAddress === PAWNISHED_PROGRAM_ADDRESS;
  if (!ours || !RUN_DISCRIMINATOR.every((byte, i) => account.data[i] === byte)) return undefined;
  const run = decodeRun(account).data;
  return run.phase === Phase.Lobby ? run : undefined;
}

/**
 * The runs our program holds, as one node sees them. On Solana those are
 * the lobbies and the runs on their way out: a run that is being played
 * belongs to its rollup, which lists it in turn.
 */
export async function runsHeld(rpc: Rpc<SolanaRpcApi>): Promise<Account<Run>[]> {
  const held = await rpc
    .getProgramAccounts(PAWNISHED_PROGRAM_ADDRESS, {
      encoding: "base64",
      commitment: "confirmed",
      filters: [
        { dataSize: BigInt(getRunSize()) },
        {
          memcmp: {
            offset: 0n,
            bytes: getBase58Decoder().decode(RUN_DISCRIMINATOR) as Base58EncodedBytes,
            encoding: "base58",
          },
        },
      ],
    })
    .send();
  return held.map(({ pubkey, account }) => decodeRun(parseBase64RpcAccount(pubkey, account)));
}

/**
 * The lobby a player who wants a room of this size and purse should go to:
 * the one that has waited longest, among those opened after `since` (in
 * seconds, as Solana counts time) that still have a seat. None if a new
 * room has to be opened.
 */
export async function openLobby(
  rpc: Rpc<SolanaRpcApi>,
  room: RoomSize,
  dungeon: Dungeon,
  purse: bigint,
  since: number,
): Promise<Address | undefined> {
  const open = (await runsHeld(rpc))
    .filter(
      ({ data }) =>
        data.phase === Phase.Lobby &&
        data.room === room &&
        data.dungeon === dungeon &&
        data.purse === purse &&
        data.openedAt > since &&
        seated(data).length < seatsOf(room),
    )
    // Whoever asks gets the same answer, also for two opened in the same second.
    .sort((a, b) => Number(a.data.openedAt - b.data.openedAt) || (a.address < b.address ? -1 : 1));
  return open[0]?.address;
}
