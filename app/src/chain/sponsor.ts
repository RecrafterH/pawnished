import {
  appendTransactionMessageInstructions,
  createNoopSigner,
  createSolanaRpc,
  createTransactionMessage,
  getBase64EncodedWireTransaction,
  partiallySignTransactionMessageWithSigners,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  type Address,
  type Instruction,
  type TransactionSigner,
} from "@solana/kit";
import { getSetComputeUnitLimitInstruction } from "@solana-program/compute-budget";
import { refusal } from "./errors";
import { SOLANA } from "./endpoints";

/** Opening a lobby hands three accounts to the rollup in one transaction. */
const COMPUTE_UNITS = 400_000;

/**
 * The team's wallet, reached through the payer service. Players own no SOL:
 * whatever happens on Solana is paid by the team, and signed by the player
 * only where the program asks for their word.
 */
export class Sponsor {
  private readonly rpc = createSolanaRpc(SOLANA);

  private constructor(
    private readonly url: string,
    readonly signer: TransactionSigner,
  ) {}

  static async find(url: string): Promise<Sponsor> {
    const reply = await fetch(url);
    if (!reply.ok) throw new Error(`The payer service does not answer (${reply.status}).`);
    const { payer } = (await reply.json()) as { payer: Address };
    // Stands in for the team's signature, which the service adds.
    return new Sponsor(url, createNoopSigner(payer));
  }

  /** Has the team pay for and send a transaction, and waits until it is in. */
  async send(...instructions: Instruction[]): Promise<void> {
    const { value: blockhash } = await this.rpc.getLatestBlockhash().send();
    const message = pipe(
      createTransactionMessage({ version: "legacy" }),
      (m) => setTransactionMessageFeePayerSigner(this.signer, m),
      (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
      (m) =>
        appendTransactionMessageInstructions(
          [getSetComputeUnitLimitInstruction({ units: COMPUTE_UNITS }), ...instructions],
          m,
        ),
    );
    const signed = await partiallySignTransactionMessageWithSigners(message);
    const reply = await fetch(this.url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ transaction: getBase64EncodedWireTransaction(signed) }),
    });
    if (!reply.ok) {
      const { error } = (await reply.json().catch(() => ({}))) as { error?: string };
      const message = error ?? `The payer service does not answer (${reply.status}).`;
      throw refusal({ message }) ?? new Error(message);
    }
  }
}
