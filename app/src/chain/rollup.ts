import {
  appendTransactionMessageInstructions,
  createSignableMessage,
  createSolanaRpc,
  createSolanaRpcSubscriptions,
  createTransactionMessage,
  getBase58Decoder,
  getBase64EncodedWireTransaction,
  isMessagePartialSigner,
  parseBase64RpcAccount,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Address,
  type EncodedAccount,
  type Instruction,
  type MaybeEncodedAccount,
  type TransactionSigner,
} from "@solana/kit";
import { getSetComputeUnitLimitInstruction } from "@solana-program/compute-budget";
import { SLOTS_PER_SECOND } from "../generated";
import { SIGNED_IN_ONLY } from "./endpoints";
import { refusal } from "./errors";

/** A rollup blockhash is good for a minute; ours is never older than this. */
const BLOCKHASH_MS = 20_000;
/** A transaction the rollup has not taken in this long counts as not sent. */
const SEND_MS = 10_000;
/** How often the slot clock is set against the rollup's. */
const CLOCK_MS = 2_000;
/** How long to wait before watching an account again after the connection dropped. */
const RECONNECT_MS = 1_000;
/** Enough for the largest catch-up of ticks in a full room. */
const COMPUTE_UNITS = 400_000;

type Blockhash = Parameters<typeof setTransactionMessageLifetimeUsingBlockhash>[0];

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Signs a key in to the private rollup and returns its address with the
 * token that says so: the rollup hands out a challenge, the key signs it,
 * and the token it gets back goes on every request.
 */
export async function signedIn(url: string, signer: TransactionSigner): Promise<string> {
  if (!isMessagePartialSigner(signer)) throw new Error("This key cannot sign in to the rollup.");
  const asked = await fetch(`${url}/auth/challenge?pubkey=${signer.address}`);
  const { challenge } = (await asked.json()) as { challenge?: string };
  if (!challenge) throw new Error(`The rollup does not answer (${asked.status}).`);
  const [signed] = await signer.signMessages([
    createSignableMessage(new TextEncoder().encode(challenge)),
  ]);
  const signature = getBase58Decoder().decode(signed[signer.address]);
  const reply = await fetch(`${url}/auth/login`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ pubkey: signer.address, challenge, signature }),
  });
  const { token } = (await reply.json()) as { token?: string };
  if (!token) throw new Error(`The rollup does not answer (${reply.status}).`);
  return `${url}?token=${token}`;
}

/**
 * One connection to the rollup a run is played on. Sending is a single
 * request: the rollup runs the transaction before it answers, and it charges
 * no fee, so the signer needs no SOL.
 */
export class Rollup {
  private readonly rpc;
  private readonly live;
  private readonly timers: ReturnType<typeof setInterval>[] = [];
  private readonly closed = new AbortController();
  private blockhash!: Blockhash;
  private clock = { slot: 0, at: 0 };
  private sent = 0;

  private constructor(
    private readonly url: string,
    private readonly signer: TransactionSigner,
  ) {
    this.rpc = createSolanaRpc(url);
    this.live = createSolanaRpcSubscriptions(url.replace(/^http/, "ws"));
  }

  static async open(url: string, signer: TransactionSigner): Promise<Rollup> {
    const rollup = new Rollup(url === SIGNED_IN_ONLY ? await signedIn(url, signer) : url, signer);
    await Promise.all([rollup.renew(), rollup.setClock()]);
    rollup.timers.push(
      setInterval(() => rollup.renew().catch(() => {}), BLOCKHASH_MS),
      setInterval(() => rollup.setClock().catch(() => {}), CLOCK_MS),
    );
    return rollup;
  }

  close(): void {
    this.timers.forEach(clearInterval);
    this.closed.abort();
  }

  /** The rollup's slot right now, reckoned from the last time we asked. */
  slot(): number {
    const elapsed = performance.now() - this.clock.at;
    return this.clock.slot + (elapsed * Number(SLOTS_PER_SECOND)) / 1000;
  }

  /** Sends a transaction. Rejects with `Refused` if the program said no. */
  async send(...instructions: Instruction[]): Promise<void> {
    // Two transactions with the same content and blockhash are one and the
    // same to the rollup. Ticks are like that, so the compute limit, which
    // every transaction carries anyway, also tells them apart.
    const units = COMPUTE_UNITS + (this.sent++ % 1000);
    const message = pipe(
      createTransactionMessage({ version: "legacy" }),
      (m) => setTransactionMessageFeePayerSigner(this.signer, m),
      (m) => setTransactionMessageLifetimeUsingBlockhash(this.blockhash, m),
      (m) =>
        appendTransactionMessageInstructions(
          [getSetComputeUnitLimitInstruction({ units }), ...instructions],
          m,
        ),
    );
    const wire = getBase64EncodedWireTransaction(await signTransactionMessageWithSigners(message));
    // Asked by hand: the rollup reports every failure under one error code
    // and puts the reason in the message, which the RPC client would drop.
    const reply = await fetch(this.url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "sendTransaction",
        params: [wire, { encoding: "base64" }],
      }),
      signal: AbortSignal.timeout(SEND_MS),
    });
    if (!reply.ok) throw new Error(`The rollup does not answer (${reply.status}).`);
    const { error } = (await reply.json()) as { error?: { message: string } };
    if (error) throw refusal(error) ?? new Error(error.message);
  }

  async fetch(address: Address): Promise<MaybeEncodedAccount> {
    const { value } = await this.rpc
      .getAccountInfo(address, { encoding: "base64", commitment: "processed" })
      .send();
    return parseBase64RpcAccount(address, value);
  }

  /**
   * Calls `seen` with the account as it is now and after every change, and
   * keeps doing so if the connection drops in between.
   */
  watch(address: Address, seen: (account: EncodedAccount) => void): void {
    const abortSignal = this.closed.signal;
    const options = { encoding: "base64", commitment: "processed" } as const;
    const follow = async () => {
      while (!abortSignal.aborted) {
        try {
          // Subscribed before the first look, so nothing in between is missed.
          const changes = await this.live
            .accountNotifications(address, options)
            .subscribe({ abortSignal });
          const now = await this.fetch(address);
          if (now.exists) seen(now);
          for await (const { value } of changes) {
            // Once an account has gone home the rollup shows it empty.
            const [data] = value.data;
            if (data) seen(parseBase64RpcAccount(address, value));
          }
        } catch (error) {
          if (!abortSignal.aborted) console.warn("lost sight of", address, error);
        }
        await sleep(RECONNECT_MS);
      }
    };
    void follow();
  }

  private async renew(): Promise<void> {
    const { value } = await this.rpc.getLatestBlockhash({ commitment: "processed" }).send();
    this.blockhash = value;
  }

  /** Sets our slot clock against the rollup's. */
  async setClock(): Promise<void> {
    const asked = performance.now();
    const slot = await this.rpc.getSlot({ commitment: "processed" }).send();
    const answered = performance.now();
    this.clock = { slot: Number(slot), at: (asked + answered) / 2 };
  }
}
