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
// only and is meant to sit behind a reverse proxy that writes who is asking
// into `X-Forwarded-For` (`PROXIES` says how many stand in front of it: 1
// with the page calling a proxy on this machine). Each visitor gets an
// hourly allowance of instructions, so that no one script can empty the
// wallet or the faucet.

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
  type Base64EncodedWireTransaction,
  type ReadonlyUint8Array,
  type Signature,
  type Transaction,
} from "@solana/kit";
import {
  COMPUTE_BUDGET_PROGRAM_ADDRESS,
  ComputeBudgetInstruction,
  identifyComputeBudgetInstruction,
} from "@solana-program/compute-budget";
import {
  ASSOCIATED_TOKEN_PROGRAM_ADDRESS,
  AssociatedTokenInstruction,
  identifyAssociatedTokenInstruction,
} from "@solana-program/token";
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
/** How long one look at whether it is in may take. */
const CHECK_MS = 5_000;
/** How often a transaction that is not in yet is sent again. */
const RESEND_MS = 2_000;

/** How often the sponsor's balance is read. */
const BALANCE_MS = 30_000;
/** Below this the log asks for a refill. */
const LOW_LAMPORTS = 200_000_000n;
/** Below this nothing new is started. What is left pays for bringing runs home. */
const EMPTY_LAMPORTS = 50_000_000n;
/**
 * What one visitor is paid for in an hour: far more than an hour of play
 * takes, and far less than it takes to do harm. A visitor is an address,
 * and a room full of players on one network shares it, so there is room
 * for many of them: a run takes about ten instructions, and a claim fills
 * a purse for two runs.
 */
const HOURLY = { instructions: 1_500, claims: 30 };
/** How many proxies stand between the visitor and us, each adding to `X-Forwarded-For`. */
const PROXIES = Math.max(1, Number(process.env.PROXIES ?? 1));
const HOUR_MS = 3_600_000;

/**
 * What the team pays for, and where in each instruction its wallet may
 * stand, by the place of the account: as the payer of rent, or as whoever
 * gets rent back. The sponsor signs every transaction, so anywhere else its
 * signature would stand in for a player's, or its wallet for theirs.
 *
 * That covers the faucet, everything a run needs on Solana, a pawn ticket,
 * the fee of a payment at the Usurer's stall, a purchase from the Merchant
 * in town, a listing, a sale or a scrapped ticket on the Pawn Exchange, a
 * name, an errand for the Usurer, and what a guest brings along when they
 * sign in. The rent of a listing comes back when it is sold or taken down,
 * and that of a name when it is given up.
 */
const SPONSOR_STANDS: ReadonlyMap<PawnishedInstruction, readonly number[]> = new Map([
  [PawnishedInstruction.ClaimHeller, [0]],
  [PawnishedInstruction.CreateRun, [0]],
  [PawnishedInstruction.JoinRun, [0]],
  [PawnishedInstruction.LeaveLobby, [4, 5]],
  [PawnishedInstruction.StartRun, [0]],
  [PawnishedInstruction.DelegatePlayer, [0]],
  [PawnishedInstruction.MintTicket, [0]],
  [PawnishedInstruction.ClosePlayer, [5, 6]],
  [PawnishedInstruction.Repay, []],
  [PawnishedInstruction.StockUp, [0]],
  [PawnishedInstruction.ListTicket, [0]],
  [PawnishedInstruction.CancelListing, [1]],
  [PawnishedInstruction.BuyTicket, [0, 3]],
  [PawnishedInstruction.ScrapTicket, []],
  [PawnishedInstruction.CarryHeller, [0]],
  [PawnishedInstruction.CarryTicket, [0]],
  [PawnishedInstruction.CarryDebtor, [0]],
  [PawnishedInstruction.CarryBag, [0]],
  [PawnishedInstruction.SetName, [0, 5]],
  [PawnishedInstruction.TakeErrand, [0]],
  [PawnishedInstruction.SendErrand, [0]],
  [PawnishedInstruction.DropErrand, [2]],
]);
/**
 * Where a payout names the HELLER account it pays into. Whoever closed
 * theirs meanwhile gets a plain one opened for it by our crank, in the same
 * transaction, and nothing more: the team pays for that one and for no
 * other. A player's page never asks for one.
 */
const PAID_INTO: ReadonlyMap<PawnishedInstruction, number> = new Map([
  [PawnishedInstruction.LeaveLobby, 7],
  [PawnishedInstruction.ClosePlayer, 8],
]);
/** Where the account to be opened stands in the associated token program's instruction. */
const OPENED = 1;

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
  PawnishedInstruction.CarryDebtor,
  PawnishedInstruction.CarryBag,
  PawnishedInstruction.SetName,
  PawnishedInstruction.TakeErrand,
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
const spent = new Map<string, { since: number; instructions: number; claims: number }>();
setInterval(() => {
  for (const [visitor, { since }] of spent) {
    if (Date.now() - since >= HOUR_MS) spent.delete(visitor);
  }
}, HOUR_MS);

/**
 * Who is asking. The proxies in front of us each add the address they were
 * reached from to the end of `X-Forwarded-For`, so the one `PROXIES` from
 * the end is the visitor's, whatever the visitor wrote in front of it. A
 * request that came through none is from this machine: our own crank.
 */
function visitorOf(request: IncomingMessage): string | undefined {
  const named = request.headers["x-forwarded-for"];
  const hops = (Array.isArray(named) ? named.join(",") : (named ?? ""))
    .split(",")
    .map((hop) => hop.trim())
    .filter(Boolean);
  if (hops.length === 0) {
    const local = ["127.0.0.1", "::1", "::ffff:127.0.0.1"].includes(
      request.socket.remoteAddress ?? "",
    );
    if (local) return undefined;
    throw new Rejected("unknown visitor", 403);
  }
  return hops[Math.max(0, hops.length - PROXIES)];
}

/** Counts what a transaction asks for against its visitor's allowance. Our crank has none. */
function allow(visitor: string | undefined, instructions: number, claims: number): void {
  if (!visitor) return;
  let used = spent.get(visitor);
  if (!used || Date.now() - used.since >= HOUR_MS) {
    used = { since: Date.now(), instructions: 0, claims: 0 };
    spent.set(visitor, used);
  }
  if (
    used.instructions + instructions > HOURLY.instructions ||
    used.claims + claims > HOURLY.claims
  ) {
    throw new Rejected("The house has paid enough for you this hour. Come back later.", 429);
  }
  used.instructions += instructions;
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
  // The accounts payouts pay into, and those the team is asked to open.
  const paidInto = new Set<string>();
  const opened: string[] = [];
  for (const instruction of message.instructions) {
    const program = message.staticAccounts[instruction.programAddressIndex];
    const data = instruction.data ?? new Uint8Array();
    const kind = program === PAWNISHED_PROGRAM_ADDRESS ? sponsoredKind(data) : undefined;
    const accounts = (instruction.accountIndices ?? []).map(
      (index) => message.staticAccounts[index],
    );
    if (program === ASSOCIATED_TOKEN_PROGRAM_ADDRESS && opensOne(data)) {
      // The team pays for it as the payer of its rent, and stands nowhere else.
      if (accounts.some((account, place) => account === sponsor.address && place !== 0)) {
        throw new Rejected("the team's wallet stands in no player's place");
      }
      opened.push(accounts[OPENED]);
      continue;
    }
    if (kind !== undefined) {
      const stands = SPONSOR_STANDS.get(kind)!;
      const misplaced = accounts.some(
        (account, place) => account === sponsor.address && !stands.includes(place),
      );
      if (misplaced) throw new Rejected("the team's wallet stands in no player's place");
      const into = PAID_INTO.get(kind);
      if (into !== undefined) paidInto.add(accounts[into]);
      ours.push(kind);
    } else if (program !== COMPUTE_BUDGET_PROGRAM_ADDRESS || !isComputeLimit(data)) {
      throw new Rejected("the team does not pay for this instruction");
    }
  }
  if (ours.length === 0) throw new Rejected("nothing here for the team to pay for");
  // The program checks that what a payout pays into is the player's own
  // HELLER account, so an account opened for anything else fails with it.
  if (opened.some((account) => account === undefined || !paidInto.has(account))) {
    throw new Rejected("the team opens an account only for a payout into it");
  }
  const visitor = visitorOf(request);
  // Its rent would be the player's to take back, so only the crank asks.
  if (opened.length > 0 && visitor !== undefined) {
    throw new Rejected("only the crank has an account opened");
  }
  if (balance < EMPTY_LAMPORTS && ours.some((kind) => COSTLY.has(kind))) {
    throw new Rejected("The house is out of coin. Try again shortly.", 503);
  }
  const claims = ours.filter((kind) => kind === PawnishedInstruction.ClaimHeller).length;
  allow(visitor, ours.length, claims);
  return transaction;
}

/** Which of the instructions we pay for this is, if any. */
function sponsoredKind(data: ReadonlyUint8Array): PawnishedInstruction | undefined {
  try {
    const kind = identifyPawnishedInstruction(data);
    return SPONSOR_STANDS.has(kind) ? kind : undefined;
  } catch {
    return undefined;
  }
}

/** Whether this opens an associated token account, and leaves one that is there alone. */
function opensOne(data: ReadonlyUint8Array): boolean {
  try {
    return (
      identifyAssociatedTokenInstruction(data) ===
      AssociatedTokenInstruction.CreateAssociatedTokenIdempotent
    );
  } catch {
    return false;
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

async function confirmed(signature: Signature, wire: Base64EncodedWireTransaction): Promise<void> {
  const deadline = Date.now() + CONFIRM_MS;
  let sentAt = Date.now();
  while (Date.now() < deadline) {
    // A node may drop it on the way. The same bytes have the same signature, so it lands once at most.
    if (Date.now() - sentAt >= RESEND_MS) {
      sentAt = Date.now();
      rpc
        .sendTransaction(wire, { encoding: "base64", skipPreflight: true })
        .send()
        .catch(() => {});
    }
    // A check that fails or hangs is asked again: the transaction is out, and most likely in.
    const left = Math.min(deadline - Date.now(), CHECK_MS);
    const status = await rpc
      .getSignatureStatuses([signature])
      .send({ abortSignal: AbortSignal.timeout(Math.max(left, 1)) })
      .then(({ value }) => value[0])
      .catch(() => undefined);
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
  await confirmed(signature, wire);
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
