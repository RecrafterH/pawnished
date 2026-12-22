import {
  appendTransactionMessageInstructions,
  createTransactionMessage,
  getBase64EncodedWireTransaction,
  getSignatureFromTransaction,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Address,
  type createSolanaRpc,
  type Instruction,
  type Transaction,
  type TransactionSigner,
} from "@solana/kit";
import { getSetComputeUnitLimitInstruction } from "@solana-program/compute-budget";
import { refusal } from "./errors";

type Rpc = ReturnType<typeof createSolanaRpc>;
type Blockhash = Parameters<typeof setTransactionMessageLifetimeUsingBlockhash>[0];

/** Opening a lobby hands three accounts to the rollup in one transaction. */
const COMPUTE_UNITS = 400_000;
/** Solana drops a transaction after about a minute. */
const CONFIRM_MS = 60_000;

/** Asks for accounts a hundred at a time, which is all a node gives at once. */
export async function each<T>(addresses: Address[], fetch: (some: Address[]) => Promise<T[]>) {
  const hundreds = [];
  for (let i = 0; i < addresses.length; i += 100) hundreds.push(addresses.slice(i, i + 100));
  return (await Promise.all(hundreds.map(fetch))).flat();
}

/** One transaction for Solana, with its fee on `payer`. */
export function compose(
  payer: TransactionSigner,
  blockhash: Blockhash,
  instructions: Instruction[],
) {
  return pipe(
    createTransactionMessage({ version: "legacy" }),
    (m) => setTransactionMessageFeePayerSigner(payer, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) =>
      appendTransactionMessageInstructions(
        [getSetComputeUnitLimitInstruction({ units: COMPUTE_UNITS }), ...instructions],
        m,
      ),
  );
}

/**
 * Sends a transaction that a player pays for out of their own wallet, and
 * waits until it is in. Rejects with `Refused` if the program said no.
 */
export async function sendPaidBy(
  rpc: Rpc,
  payer: TransactionSigner,
  instructions: Instruction[],
): Promise<string> {
  const { value: blockhash } = await rpc.getLatestBlockhash().send();
  return sendSigned(
    rpc,
    await signTransactionMessageWithSigners(compose(payer, blockhash, instructions)),
  );
}

/** Sends a transaction that has all its signatures, waits until it is in, and returns its signature. */
export async function sendSigned(rpc: Rpc, signed: Transaction): Promise<string> {
  const signature = getSignatureFromTransaction(signed);
  try {
    await rpc
      .sendTransaction(getBase64EncodedWireTransaction(signed), {
        encoding: "base64",
        preflightCommitment: "confirmed",
      })
      .send();
  } catch (error) {
    throw refusal(error) ?? error;
  }
  const deadline = Date.now() + CONFIRM_MS;
  while (Date.now() < deadline) {
    const { value } = await rpc.getSignatureStatuses([signature]).send();
    const status = value[0];
    if (status?.err) throw new Error("The transaction failed on Solana.");
    const seen = status?.confirmationStatus;
    if (seen === "confirmed" || seen === "finalized") return signature;
    await new Promise((resolve) => setTimeout(resolve, 400));
  }
  throw new Error("Solana did not confirm the transaction in time.");
}
