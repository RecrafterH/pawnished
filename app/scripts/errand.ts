// Proves on devnet that an errand is private: it takes one for a player in
// a lobby, has it sealed and dealt on MagicBlock's private rollup, and then
// asks for it as the player, as a rival who has signed in with a key of
// their own, and as someone who has not signed in at all. Needs the payer
// service: `pnpm payer`, then `pnpm errand`.
import {
  createSolanaRpc,
  generateKeyPairSigner,
  parseBase64RpcAccount,
  type Address,
} from "@solana/kit";
import { contractOf } from "../src/chain/contracts";
import { SIGNED_IN_ONLY, SOLANA } from "../src/chain/endpoints";
import { errandOf, JOB_NAMES, openErrand, sealErrand, takeErrand } from "../src/chain/errand";
import { Heller } from "../src/chain/heller";
import { Rollup, signedIn } from "../src/chain/rollup";
import { PURSE } from "../src/chain/session";
import { Sponsor } from "../src/chain/sponsor";
import {
  decodeErrand,
  Dungeon,
  findBagPda,
  findPlayerPda,
  findRunPda,
  getCreateRunInstructionAsync,
  getDropErrandInstruction,
  getLeaveLobbyInstructionAsync,
  Hero,
  PAWNISHED_PROGRAM_ADDRESS,
  Region,
  RoomSize,
} from "../src/generated";

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
type Answer = { result?: any; error?: { code: number; message: string } };

/** One question to a rollup, as whoever the address signs in. */
async function ask(url: string, method: string, params: unknown[]): Promise<Answer> {
  const reply = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  if (!reply.ok) return { error: { code: reply.status, message: await reply.text() } };
  return (await reply.json()) as Answer;
}

async function until<T>(what: string, look: () => Promise<T | undefined>): Promise<T> {
  for (let tries = 0; tries < 60; tries++) {
    const seen = await look();
    if (seen !== undefined) return seen;
    await sleep(1000);
  }
  throw new Error(`gave up waiting for ${what}`);
}

let leaks = 0;
function check(kept: boolean, line: string): void {
  if (!kept) leaks += 1;
  console.log(`${kept ? "  ok  " : " LEAK "} ${line}`);
}

const [reader, rival] = [await generateKeyPairSigner(), await generateKeyPairSigner()];
const sponsor = await Sponsor.find(process.env.PAYER ?? "http://127.0.0.1:8787");
const heller = await Heller.find();
const solana = createSolanaRpc(SOLANA);
const payer = sponsor.signer;
const wallet = reader.address;

// A lobby with the reader in it, played on an ordinary rollup. Only the
// errand goes to the private one.
const runId = BigInt(Date.now());
const [[run], walletHeller, contract, [bag]] = await Promise.all([
  findRunPda({ wallet, runId }),
  heller.accountOf(wallet),
  contractOf(wallet, Hero.Garrick),
  findBagPda({ wallet }),
]);
const [player] = await findPlayerPda({ run, wallet });
const errand = await errandOf(run, wallet);
await sponsor.send([await heller.claim(payer, wallet)]);
await sponsor.send([
  await getCreateRunInstructionAsync({
    payer,
    wallet: reader,
    runId,
    room: RoomSize.Solo,
    dungeon: Dungeon.OldMint,
    region: Region.Asia,
    purse: PURSE,
    hero: Hero.Garrick,
    session: wallet,
    mint: heller.mint,
    walletHeller,
    contract,
  }),
]);
await sponsor.send(await takeErrand(payer, run, player, wallet));
console.log(`errand ${errand} taken in lobby ${run} and sent off`);

const opts = { encoding: "base64", commitment: "processed" };
const [asReader, asRival] = [
  await signedIn(SIGNED_IN_ONLY, reader),
  await signedIn(SIGNED_IN_ONLY, rival),
];
const sheet = async (url: string) => {
  const { result } = await ask(url, "getAccountInfo", [errand, opts]);
  if (!result?.value) return undefined;
  const account = parseBase64RpcAccount(errand, result.value);
  return account.programAddress === PAWNISHED_PROGRAM_ADDRESS
    ? decodeErrand(account).data
    : undefined;
};
await until("the errand on the private rollup", () => sheet(asReader));
console.log("unsealed, it is an empty sheet on the private rollup");

const rollup = await Rollup.open(SIGNED_IN_ONLY, reader);
await rollup.send(await sealErrand(reader, errand));
const job = await until("the oracle to deal the job", async () => {
  const seen = await sheet(asReader);
  return seen?.job.__option === "Some" ? seen.job.value : undefined;
});
console.log(`sealed and dealt. Its reader sees: ${JOB_NAMES[job]}`);

console.log("the account:");
check(
  (await sheet(asRival)) === undefined,
  "a rival signed in with their own key is shown nothing",
);
const anonymous = await ask(SIGNED_IN_ONLY, "getAccountInfo", [errand, opts]);
check(!anonymous.result?.value, "someone who has not signed in is shown nothing");
const many = await ask(asRival, "getMultipleAccounts", [[errand], opts]);
check(!many.result?.value?.[0], "nor when the rival asks for it among several accounts");
const listed = await ask(asRival, "getProgramAccounts", [PAWNISHED_PROGRAM_ADDRESS, opts]);
const found = ((listed.result ?? []) as { pubkey: Address }[]).some((a) => a.pubkey === errand);
check(!found, "nor when the rival lists every account of the program");

console.log("the transactions that wrote it:");
const signaturesOf = async (url: string, of: Address) =>
  ((await ask(url, "getSignaturesForAddress", [of])).result ?? []) as { signature: string }[];
const history = (url: string) => signaturesOf(url, errand);
const mine = await history(asReader);
console.log(`  its reader finds ${mine.length} of them`);
check((await history(asRival)).length === 0, "a rival finds none by its address");
const full = { encoding: "json", maxSupportedTransactionVersion: 0, commitment: "confirmed" };
/** What a reply to getTransaction gives away: the accounts it names, what it did, what it logged. */
const told = (result: any): number =>
  (result?.transaction?.message?.accountKeys ?? []).length +
  (result?.transaction?.message?.instructions ?? []).length +
  (result?.meta?.logMessages ?? []).length;
for (const { signature } of mine) {
  const short = `${signature.slice(0, 8)}…`;
  const { result: sent } = await ask(asReader, "getTransaction", [signature, full]);
  if (!sent) continue;
  // The rollup owns up to a signature it is handed, and says nothing of what it did.
  const { result: theirs } = await ask(asRival, "getTransaction", [signature, full]);
  check(
    told(sent) > 0 && told(theirs) === 0,
    `handed signature ${short}, a rival is told nothing of it (its reader: ${told(sent)} parts)`,
  );
  const block = await ask(asRival, "getBlock", [
    sent.slot,
    { ...full, transactionDetails: "full" },
  ]);
  const inside = (
    (block.result?.transactions ?? []) as { transaction: { signatures: string[] } }[]
  ).some(({ transaction }) => transaction.signatures.includes(signature));
  check(!inside, `nor do they find it in block ${sent.slot}`);
  // Nor by any address it names, all of which anyone knows.
  const keys = (sent.transaction?.message?.accountKeys ?? []) as Address[];
  const lists = await Promise.all(keys.map((key) => signaturesOf(asRival, key)));
  check(
    !lists.flat().some((found) => found.signature === signature),
    `nor by any of the ${keys.length} addresses it names`,
  );
}

// Opened, it is anyone's to read on Solana, and says what the reader saw.
await rollup.send(await openErrand(reader, errand));
rollup.close();
const home = await until("the errand back on Solana", async () => {
  const { value } = await solana.getAccountInfo(errand, { encoding: "base64" }).send();
  if (!value) return undefined;
  const account = parseBase64RpcAccount(errand, value);
  return account.programAddress === PAWNISHED_PROGRAM_ADDRESS
    ? decodeErrand(account).data
    : undefined;
});
const shown = home.job.__option === "Some" ? home.job.value : undefined;
console.log("opened:");
check(shown === job, "back on Solana everyone reads the job its reader was dealt");

// The lobby is given up again, and the errand thrown away with it.
await sponsor.send([
  await getLeaveLobbyInstructionAsync({
    leaver: reader,
    run,
    player,
    playerRent: payer.address,
    runRent: payer.address,
    walletHeller,
    bag,
  }),
]);
await sponsor.send([getDropErrandInstruction({ errand, player, rent: payer.address })]);
console.log(leaks ? `${leaks} LEAKS` : "private: nothing leaked");
process.exit(leaks ? 1 : 0);
