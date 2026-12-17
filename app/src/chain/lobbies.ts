import {
  getBase58Decoder,
  parseBase64RpcAccount,
  type Address,
  type Base58EncodedBytes,
  type MaybeEncodedAccount,
  type Rpc,
  type SolanaRpcApi,
} from "@solana/kit";
import {
  decodeRun,
  getRunSize,
  PAWNBOUND_PROGRAM_ADDRESS,
  Phase,
  RoomSize,
  RUN_DISCRIMINATOR,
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

/** The wallets that sit in a room, in seat order. */
export const seated = (run: Run) => run.seats.filter((wallet) => wallet !== EMPTY_SEAT);

/**
 * Reads an account as a lobby, if it is one. Only our program can put a
 * run's mark on an account it owns, so nothing else passes for a lobby.
 */
export function asLobby(account: MaybeEncodedAccount): Run | undefined {
  const ours = account.exists && account.programAddress === PAWNBOUND_PROGRAM_ADDRESS;
  if (!ours || !RUN_DISCRIMINATOR.every((byte, i) => account.data[i] === byte)) return undefined;
  const run = decodeRun(account).data;
  return run.phase === Phase.Lobby ? run : undefined;
}

/**
 * The lobby a player who wants a room of this size and purse should go to:
 * the one that has waited longest, among those opened after `since` (in
 * seconds, as Solana counts time) that still have a seat. None if a new
 * room has to be opened.
 *
 * Runs that are being played belong to the rollup, so the ones our program
 * still holds on Solana are only the lobbies and the few on their way out.
 */
export async function openLobby(
  rpc: Rpc<SolanaRpcApi>,
  room: RoomSize,
  purse: bigint,
  since: number,
): Promise<Address | undefined> {
  const held = await rpc
    .getProgramAccounts(PAWNBOUND_PROGRAM_ADDRESS, {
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
  const open = held
    .map(({ pubkey, account }) => decodeRun(parseBase64RpcAccount(pubkey, account)))
    .filter(
      ({ data }) =>
        data.phase === Phase.Lobby &&
        data.room === room &&
        data.purse === purse &&
        data.openedAt > since &&
        seated(data).length < seatsOf(room),
    )
    .sort((a, b) => Number(a.data.openedAt - b.data.openedAt));
  return open[0]?.address;
}
