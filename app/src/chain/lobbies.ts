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
  PAWNISHED_PROGRAM_ADDRESS,
  Phase,
  RoomSize,
  RUN_DISCRIMINATOR,
  SLOTS_PER_SECOND,
  type Run,
} from "../generated";

/** What Solana holds in a seat nobody has taken. */
const EMPTY_SEAT = "11111111111111111111111111111111";

/** How many players a room takes. */
export function seatsOf(room: RoomSize): number {
  return { [RoomSize.Solo]: 1, [RoomSize.Duel]: 2, [RoomSize.Squad]: 4, [RoomSize.Full]: 8 }[room];
}

/** How many slimes a room starts with, as the program has it for its maps. */
export function packOf(room: RoomSize): number {
  return { [RoomSize.Solo]: 7, [RoomSize.Duel]: 7, [RoomSize.Squad]: 17, [RoomSize.Full]: 24 }[
    room
  ];
}

/** The hits the master of a room's dungeon takes, as the program has it. */
export function masterHealth(room: RoomSize): number {
  return { [RoomSize.Solo]: 12, [RoomSize.Duel]: 18, [RoomSize.Squad]: 30, [RoomSize.Full]: 48 }[
    room
  ];
}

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

/**
 * The shapes of the maps for each size of room, and how many places each
 * has for its gate, in the program's order: every shape with its gate in
 * the first place, then in the next.
 */
const SMALL = { shapes: ["2x2", "2x3", "plus"], gates: 2 };
const SHAPES: Record<RoomSize, { shapes: string[]; gates: number }> = {
  [RoomSize.Solo]: SMALL,
  [RoomSize.Duel]: SMALL,
  [RoomSize.Squad]: { shapes: ["3x3", "3x3_arch"], gates: 2 },
  [RoomSize.Full]: { shapes: ["4x4", "4x4_cross"], gates: 4 },
};

/** A map as it is drawn, by the name of its files, and which of its places the gate stands in. */
export type Drawn = { name: string; gate: number };

/** The map a run is played on, once the oracle has drawn it. */
export function mapOf({ dungeon, room, layout }: Run): Drawn {
  const { shapes, gates } = SHAPES[room];
  const shape = shapes[Math.floor(layout / gates)];
  return { name: `${DUNGEONS[dungeon].files}_${shape}`, gate: layout % gates };
}

/** How long a run in a room lasts, in rollup slots, as the program has it. */
export function runSlots(room: RoomSize): number {
  const seconds = room === RoomSize.Solo || room === RoomSize.Duel ? 180 : 300;
  return seconds * Number(SLOTS_PER_SECOND);
}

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
    .sort((a, b) => Number(a.data.openedAt - b.data.openedAt));
  return open[0]?.address;
}
