// The payer service: holds the team's sponsor wallet and pays for what
// players do on Solana, so that they need no SOL. It signs nothing but this
// program's instructions for the lobby, for closing a run, for a debtor's
// contract and for the Pawn Exchange, and never sees a player's key.
//
// The sponsor wallet signs every transaction it pays for, so it must stay a
// wallet with a little SOL and nothing else: no tokens, no authority over
// anything. Then there is nothing a transaction could take from it but fees
// and rent.
//
// Run it next to the game with `pnpm payer`. It listens on this machine
// only and is meant to sit behind the game's own host, which passes on who
// is asking. Each visitor gets an hourly allowance, so that no one script
// can empty the wallet or the faucet.

import { readFileSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import {
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  getBase64EncodedWireTransaction,
  getBase64Encoder,
  getCompiledTransactionMessageDecoder,
  getSignatureFromTransaction,
  getTransactionDecoder,
  isFullySignedTransaction,
  isSolanaError,
  partiallySignTransaction,
  SOLANA_ERROR__INSTRUCTION_ERROR__CUSTOM,
  type ReadonlyUint8Array,
  type Signature,
  type Transaction,
} from "@solana/kit";
import {
  COMPUTE_BUDGET_PROGRAM_ADDRESS,
  ComputeBudgetInstruction,
  identifyComputeBudgetInstruction,
} from "@solana-program/compute-budget";
import { SOLANA } from "../src/chain/endpoints";
import {
  identifyPawnishedInstruction,
  PAWNISHED_PROGRAM_ADDRESS,
  PawnishedInstruction,
} from "../src/generated";

const PORT = Number(process.env.PORT ?? 8787);
const KEY_FILE = process.env.PAYER_KEY ?? new URL("../../keys/sponsor.json", import.meta.url);
/** A signed transaction is at most 1232 bytes, which base64 makes 1644. */
const MAX_BODY = 2048;
/** Solana drops a transaction after about a minute. */
const CONFIRM_MS = 60_000;

/** How often the sponsor's balance is read. */
const BALANCE_MS = 30_000;
/** Below this the log asks for a refill. */
const LOW_LAMPORTS = 200_000_000n;
/** Below this nothing new is started. What is left pays for bringing runs home. */
const EMPTY_LAMPORTS = 50_000_000n;
/**
 * What one visitor is paid for in an hour: far more than an hour of play
 * takes, and far less than it takes to do harm.
 */
const HOURLY = { transactions: 400, claims: 5 };
const HOUR_MS = 3_600_000;

/**
 * What the team pays for: the faucet, everything a run needs on Solana, a
 * pawn ticket, the fee of a payment at the Usurer's stall, a purchase from
 * the Merchant in town, a listing, a sale or a scrapped ticket on the Pawn
 * Exchange, a name, an errand for the Usurer,
 * and what a guest brings along when they sign in. The rent of a listing
 * comes back when it is sold or taken down, and that of a name when it is
 * given up.
 */
const SPONSORED = new Set([
  PawnishedInstruction.ClaimHeller,
  PawnishedInstruction.CreateRun,
  PawnishedInstruction.JoinRun,
  PawnishedInstruction.LeaveLobby,
  PawnishedInstruction.StartRun,
  PawnishedInstruction.DelegatePlayer,
  PawnishedInstruction.MintTicket,
  PawnishedInstruction.ClosePlayer,
  PawnishedInstruction.Repay,
  PawnishedInstruction.StockUp,
  PawnishedInstruction.ListTicket,
  PawnishedInstruction.CancelListing,
  PawnishedInstruction.BuyTicket,
  PawnishedInstruction.ScrapTicket,
  PawnishedInstruction.CarryHeller,
  PawnishedInstruction.CarryTicket,
  PawnishedInstruction.SetName,
  PawnishedInstruction.TakeErrand,
  PawnishedInstruction.SendErrand,
  PawnishedInstruction.DropErrand,
]);
/** The ones that cost rent and rollup fees. */
const COSTLY = new Set([
  PawnishedInstruction.ClaimHeller,
  PawnishedInstruction.CreateRun,
  PawnishedInstruction.JoinRun,
  PawnishedInstruction.MintTicket,
  PawnishedInstruction.StockUp,
  PawnishedInstruction.ListTicket,
  PawnishedInstruction.BuyTicket,
  PawnishedInstruction.CarryHeller,
  PawnishedInstruction.CarryTicket,
  PawnishedInstruction.SetName,
  PawnishedInstruction.TakeErrand,
]);

/**
 * What anyone may send for anyone. Everything else is a player's own doing
 * and needs their signature, so that the sponsor's, which is on every
 * transaction, never stands in for it.
 */
const FOR_ANYONE: ReadonlySet<PawnishedInstruction> = new Set([
  PawnishedInstruction.ClaimHeller,
  PawnishedInstruction.DelegatePlayer,
  PawnishedInstruction.MintTicket,
  PawnishedInstruction.ClosePlayer,
  PawnishedInstruction.TakeErrand,
  PawnishedInstruction.SendErrand,
  PawnishedInstruction.DropErrand,
]);

const sponsor = await createKeyPairSignerFromBytes(
  Uint8Array.from(JSON.parse(readFileSync(KEY_FILE, "utf8"))),
);
const rpc = createSolanaRpc(SOLANA);

/** The sponsor's balance as last read. */
let balance = 0n;
// A bad minute on the network at the start is waited out.
for (;;) {
  try {
    await readBalance();
    break;
  } catch (error) {
    console.warn("Solana does not answer:", error);
    await new Promise((resolve) => setTimeout(resolve, 3_000));
  }
}
setInterval(() => readBalance().catch(() => {}), BALANCE_MS);

/** A request we turn down, with the HTTP status that says why. */
class Rejected extends Error {
  constructor(
    message: string,
    readonly status = 400,
  ) {
    super(message);
  }
}

async function readBalance(): Promise<void> {
  const { value } = await rpc.getBalance(sponsor.address, { commitment: "confirmed" }).send();
  balance = value;
  if (balance < LOW_LAMPORTS) {
    console.warn(`only ${Number(balance) / 1e9} SOL left, refill ${sponsor.address}`);
  }
}

/** What each visitor has been paid for since their hour began. */
const spent = new Map<string, { since: number; transactions: number; claims: number }>();
setInterval(() => {
  for (const [visitor, { since }] of spent) {
    if (Date.now() - since >= HOUR_MS) spent.delete(visitor);
  }
}, HOUR_MS);

/**
 * Counts a transaction against its visitor's allowance. The host in front
 * of us names the visitor. A request without that name is our own crank.
 */
function allow(request: IncomingMessage, claims: number): void {
  const named = request.headers["x-forwarded-for"];
  const visitor = (Array.isArray(named) ? named[0] : named)?.split(",")[0].trim();
  if (!visitor) return;
  let used = spent.get(visitor);
  if (!used || Date.now() - used.since >= HOUR_MS) {
    used = { since: Date.now(), transactions: 0, claims: 0 };
    spent.set(visitor, used);
  }
  if (used.transactions + 1 > HOURLY.transactions || used.claims + claims > HOURLY.claims) {
    throw new Rejected("The house has paid enough for you this hour. Come back later.", 429);
  }
  used.transactions += 1;
  used.claims += claims;
}

/** Decodes a transaction and checks that it is one the team pays for, for this visitor. */
function sponsored(base64: string, request: IncomingMessage): Transaction {
  let transaction, message;
  try {
    transaction = getTransactionDecoder().decode(getBase64Encoder().encode(base64));
    message = getCompiledTransactionMessageDecoder().decode(transaction.messageBytes);
  } catch {
    throw new Rejected("not a transaction");
  }
  if (
    message.version === 1 ||
    ("addressTableLookups" in message && message.addressTableLookups?.length)
  ) {
    throw new Rejected("only plain transactions are accepted");
  }
  if (message.staticAccounts[0] !== sponsor.address) {
    throw new Rejected(`the fee payer must be ${sponsor.address}`);
  }
  const ours = [];
  for (const instruction of message.instructions) {
    const program = message.staticAccounts[instruction.programAddressIndex];
    const data = instruction.data ?? new Uint8Array();
    const kind = program === PAWNISHED_PROGRAM_ADDRESS ? sponsoredKind(data) : undefined;
    if (kind !== undefined) {
      const signers = message.header.numSignerAccounts;
      const signed = instruction.accountIndices?.some((i) => i > 0 && i < signers);
      if (!FOR_ANYONE.has(kind) && !signed) {
        throw new Rejected("this needs a player's own signature");
      }
      ours.push(kind);
    } else if (program !== COMPUTE_BUDGET_PROGRAM_ADDRESS || !isComputeLimit(data)) {
      throw new Rejected("the team does not pay for this instruction");
    }
  }
  if (ours.length === 0) throw new Rejected("nothing here for the team to pay for");
  if (balance < EMPTY_LAMPORTS && ours.some((kind) => COSTLY.has(kind))) {
    throw new Rejected("The house is out of coin. Try again shortly.", 503);
  }
  allow(request, ours.filter((kind) => kind === PawnishedInstruction.ClaimHeller).length);
  return transaction;
}

/** Which of the instructions we pay for this is, if any. */
function sponsoredKind(data: ReadonlyUint8Array): PawnishedInstruction | undefined {
  try {
    const kind = identifyPawnishedInstruction(data);
    return SPONSORED.has(kind) ? kind : undefined;
  } catch {
    return undefined;
  }
}

/** A compute limit is free. A compute price is a tip out of the team's pocket, so it stays out. */
function isComputeLimit(data: ReadonlyUint8Array): boolean {
  try {
    return identifyComputeBudgetInstruction(data) === ComputeBudgetInstruction.SetComputeUnitLimit;
  } catch {
    return false;
  }
}

async function confirmed(signature: Signature): Promise<void> {
  const deadline = Date.now() + CONFIRM_MS;
  while (Date.now() < deadline) {
    const { value } = await rpc.getSignatureStatuses([signature]).send();
    const status = value[0];
    if (status?.err) {
      const plain = (_: string, value: unknown) =>
        typeof value === "bigint" ? Number(value) : value;
      throw new Rejected(`the transaction failed: ${JSON.stringify(status.err, plain)}`);
    }
    const seen = status?.confirmationStatus;
    if (seen === "confirmed" || seen === "finalized") return;
    await new Promise((resolve) => setTimeout(resolve, 400));
  }
  throw new Error("the transaction was not confirmed in time");
}

/**
 * Signs for the team. A transaction that is complete with that is sent and
 * waited for. One that still lacks a player's signature goes back as it is:
 * a wallet signs last, so that it cannot add anything to what we agreed to
 * pay for, and the player sends it.
 */
async function pay(
  base64: string,
  request: IncomingMessage,
): Promise<{ signature: Signature } | { transaction: string }> {
  const signed = await partiallySignTransaction([sponsor.keyPair], sponsored(base64, request));
  const wire = getBase64EncodedWireTransaction(signed);
  if (!isFullySignedTransaction(signed)) return { transaction: wire };
  const signature = getSignatureFromTransaction(signed);
  try {
    await rpc
      .sendTransaction(wire, { encoding: "base64", preflightCommitment: "confirmed" })
      .send();
  } catch (error) {
    throw new Rejected(reason(error));
  }
  await confirmed(signature);
  return { signature };
}

/** Why Solana turned a transaction down, with the program's error number if it gave one. */
function reason(error: unknown): string {
  for (let e = error; e instanceof Error; e = e.cause) {
    if (isSolanaError(e, SOLANA_ERROR__INSTRUCTION_ERROR__CUSTOM)) {
      return `custom program error: 0x${e.context.code.toString(16)}`;
    }
  }
  return error instanceof Error ? error.message : String(error);
}

async function body(request: IncomingMessage): Promise<string> {
  let text = "";
  for await (const chunk of request) {
    text += chunk;
    if (text.length > MAX_BODY) throw new Rejected("too large");
  }
  return text;
}

function answer(response: ServerResponse, status: number, content: object): void {
  response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(content));
}

createServer(async (request, response) => {
  try {
    if (request.method === "GET") {
      return answer(response, 200, { payer: sponsor.address, paying: balance >= EMPTY_LAMPORTS });
    }
    if (request.method !== "POST") return answer(response, 405, { error: "GET or POST" });
    let transaction;
    try {
      ({ transaction } = JSON.parse(await body(request)));
    } catch (error) {
      throw error instanceof Rejected ? error : new Rejected("not JSON");
    }
    if (typeof transaction !== "string") throw new Rejected("no transaction");
    answer(response, 200, await pay(transaction, request));
  } catch (error) {
    if (error instanceof Rejected) return answer(response, error.status, { error: error.message });
    console.error(error);
    answer(response, 502, { error: "the payer could not reach Solana" });
  }
}).listen(PORT, "127.0.0.1", () =>
  console.log(`paying as ${sponsor.address} on http://127.0.0.1:${PORT}`),
);
