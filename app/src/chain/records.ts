import {
  getBase58Decoder,
  parseBase64RpcAccount,
  type Address,
  type Base58EncodedBytes,
  type Rpc,
  type SolanaRpcApi,
} from "@solana/kit";
import {
  decodeRecord,
  getRecordSize,
  PAWNISHED_PROGRAM_ADDRESS,
  RECORD_DISCRIMINATOR,
  type Record as WalletRecord,
} from "../generated";

export type { WalletRecord };

/** What a wallet took home over all its runs, less the purses that stayed down there. */
export const profitOf = (record: WalletRecord): bigint => record.won - record.lost;

/** Every wallet's record. The program writes one when a run pays out, and nothing else does. */
export async function records(rpc: Rpc<SolanaRpcApi>): Promise<WalletRecord[]> {
  const found = await rpc
    .getProgramAccounts(PAWNISHED_PROGRAM_ADDRESS, {
      encoding: "base64",
      commitment: "confirmed",
      filters: [
        { dataSize: BigInt(getRecordSize()) },
        {
          memcmp: {
            offset: 0n,
            bytes: getBase58Decoder().decode(RECORD_DISCRIMINATOR) as Base58EncodedBytes,
            encoding: "base58",
          },
        },
      ],
    })
    .send();
  return found
    .map(({ pubkey, account }) => decodeRecord(parseBase64RpcAccount(pubkey, account)).data)
    .filter((record) => record.runs > 0);
}

/** The first `places` of the records by `score`, highest first. Nobody ranks on nothing. */
export function ranked(
  all: WalletRecord[],
  score: (record: WalletRecord) => bigint,
  places: number,
): { wallet: Address; score: bigint }[] {
  return all
    .map((record) => ({ wallet: record.wallet, score: score(record) }))
    .filter((entry) => entry.score > 0n)
    .sort((a, b) => (a.score < b.score ? 1 : a.score > b.score ? -1 : 0))
    .slice(0, places);
}
