import {
  createNoopSigner,
  createSolanaRpc,
  getBase64EncodedWireTransaction,
  getBase64Encoder,
  getTransactionDecoder,
  partiallySignTransactionMessageWithSigners,
  type Address,
  type Instruction,
  type TransactionModifyingSigner,
  type TransactionSigner,
} from "@solana/kit";
import { refusal } from "./errors";
import { HOUSE, SOLANA } from "./endpoints";
import { compose, sendSigned } from "./solana";

/** The team cannot pay just now: its wallet is empty, or its service is away. */
export class NotPaying extends Error {}

/**
 * The team's wallet, reached through the payer service. Players own no SOL:
 * whatever happens on Solana is paid by the team, and signed by the player
 * only where the program asks for their word.
 */
export class Sponsor {
  private readonly rpc = createSolanaRpc(SOLANA);
  /** Set while a wallet has been handed something to sign and has not answered. */
  asking = false;

  private constructor(
    private readonly url: string,
    readonly signer: TransactionSigner,
  ) {}

  /**
   * The team's wallet as the page knows it, from the program: nothing is
   * asked of the service until there is something to pay for.
   */
  static of(url: string): Sponsor {
    return new Sponsor(url, createNoopSigner(HOUSE));
  }

  /** The wallet the service at `url` signs with, as it says itself. */
  static async find(url: string): Promise<Sponsor> {
    const reply = await fetch(url);
    if (!reply.ok) throw new Error(`The payer service does not answer (${reply.status}).`);
    const { payer } = (await reply.json()) as { payer: Address };
    // Stands in for the team's signature, which the service adds.
    return new Sponsor(url, createNoopSigner(payer));
  }

  /** Whether the team has the coin to open new runs just now. No answer counts as no. */
  async pays(): Promise<boolean> {
    try {
      const reply = await fetch(this.url);
      return reply.ok && ((await reply.json()) as { paying: boolean }).paying;
    } catch {
      return false;
    }
  }

  /**
   * Has the team pay for a transaction, and waits until it is in. `wallet`
   * is a player's own wallet, if the transaction needs its word: it signs
   * after the team, so that it sees exactly what is sent and adds nothing.
   * Rejects with `NotPaying` if the team never took it, and with `Refused`
   * if the program said no. Resolves to its signature.
   */
  async send(instructions: Instruction[], wallet?: TransactionModifyingSigner): Promise<string> {
    const { value: blockhash } = await this.rpc.getLatestBlockhash().send();
    const signed = await partiallySignTransactionMessageWithSigners(
      compose(this.signer, blockhash, instructions),
    );
    const reply = await fetch(this.url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ transaction: getBase64EncodedWireTransaction(signed) }),
    }).catch(() => {
      throw new NotPaying("The payer service does not answer.");
    });
    const told = (await reply.json().catch(() => ({}))) as {
      error?: string;
      transaction?: string;
      signature?: string;
    };
    if (!reply.ok) {
      const message = told.error ?? `The payer service does not answer (${reply.status}).`;
      if (reply.status === 503) throw new NotPaying(message);
      // An allowance used up is worded for the player.
      if (reply.status === 429) throw new Error(message);
      const refused = refusal({ message });
      if (refused) throw refused;
      // Why the service said no is for whoever runs it, not for the player.
      console.warn(message);
      throw new Error("The house would not pay for that. Try once more.");
    }
    // Sent already, unless it came back for the wallet to sign.
    if (told.signature) return told.signature;
    if (!told.transaction) throw new Error("The payer service gave no answer it could use.");
    if (!wallet) throw new Error("A signature is missing.");
    const paid = getTransactionDecoder().decode(getBase64Encoder().encode(told.transaction));
    // The wallet is shown what we made, with the team's signature and nothing else.
    const ours = signed.messageBytes;
    const same =
      paid.messageBytes.length === ours.length &&
      paid.messageBytes.every((byte, i) => byte === ours[i]);
    if (!same) throw new Error("The payer service sent back something else. Nothing was signed.");
    this.asking = true;
    const [whole] = await wallet
      .modifyAndSignTransactions([paid])
      .finally(() => (this.asking = false));
    return sendSigned(this.rpc, whole);
  }
}
