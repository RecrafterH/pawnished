// Sets HELLER up, once per cluster: makes the mint with its whole supply,
// gives up the right to mint more, opens the game's bank and stocks the vault
// and the faucet. One transaction, so it happens entirely or not at all.
// Run again, it only reports. Needs the key that may upgrade the program:
// `pnpm bank` (TEAM_KEY and RPC override the key file and the cluster).
import { readFileSync } from "node:fs";
import {
  appendTransactionMessageInstructions,
  assertIsFullySignedTransaction,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createTransactionMessage,
  fetchEncodedAccount,
  generateKeyPairSigner,
  getBase64EncodedWireTransaction,
  getProgramDerivedAddress,
  getAddressEncoder,
  getSignatureFromTransaction,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Address,
} from "@solana/kit";
import { getSetComputeUnitLimitInstruction } from "@solana-program/compute-budget";
import { getCreateAccountInstruction } from "@solana-program/system";
import {
  AuthorityType,
  fetchToken,
  findAssociatedTokenPda,
  getCreateAssociatedTokenIdempotentInstruction,
  getInitializeMint2Instruction,
  getMintSize,
  getMintToInstruction,
  getSetAuthorityInstruction,
  getTransferInstruction,
  TOKEN_PROGRAM_ADDRESS,
} from "@solana-program/token";
import { SOLANA } from "../src/chain/endpoints";
import {
  decodeBank,
  findBankPda,
  findFaucetPda,
  findVaultPda,
  getOpenBankInstructionAsync,
  H_E_L_L_E_R as HELLER,
  HELLER_DECIMALS,
  PAWNBOUND_PROGRAM_ADDRESS,
} from "../src/generated";

/** All the HELLER there will ever be, and where it starts out. The rest stays with the team. */
const SUPPLY = 1_000_000n * HELLER;
const VAULT = 600_000n * HELLER;
const FAUCET = 100_000n * HELLER;

const UPGRADEABLE_LOADER = "BPFLoaderUpgradeab1e11111111111111111111111" as Address;

const rpc = createSolanaRpc(process.env.RPC ?? SOLANA);
const keyFile = process.env.TEAM_KEY ?? new URL("../../keys/deployer.json", import.meta.url);
const team = await createKeyPairSignerFromBytes(
  Uint8Array.from(JSON.parse(readFileSync(keyFile, "utf8"))),
);
const [[bank], [vault], [faucet]] = await Promise.all([
  findBankPda(),
  findVaultPda(),
  findFaucetPda(),
]);
const coins = (units: bigint) => `${units / HELLER} HELLER`;

let opened = await fetchEncodedAccount(rpc, bank, { commitment: "confirmed" });
if (!opened.exists) {
  const mint = await generateKeyPairSigner();
  const [reserve] = await findAssociatedTokenPda({
    owner: team.address,
    mint: mint.address,
    tokenProgram: TOKEN_PROGRAM_ADDRESS,
  });
  const [programData] = await getProgramDerivedAddress({
    programAddress: UPGRADEABLE_LOADER,
    seeds: [getAddressEncoder().encode(PAWNBOUND_PROGRAM_ADDRESS)],
  });
  const space = BigInt(getMintSize());
  const rent = await rpc.getMinimumBalanceForRentExemption(space).send();
  const move = (destination: Address, amount: bigint) =>
    getTransferInstruction({ source: reserve, destination, authority: team, amount });

  const openBank = await getOpenBankInstructionAsync({ team, programData, mint: mint.address });

  const { value: blockhash } = await rpc.getLatestBlockhash().send();
  const message = pipe(
    createTransactionMessage({ version: "legacy" }),
    (m) => setTransactionMessageFeePayerSigner(team, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) =>
      appendTransactionMessageInstructions(
        [
          getSetComputeUnitLimitInstruction({ units: 200_000 }),
          getCreateAccountInstruction({
            payer: team,
            newAccount: mint,
            lamports: rent,
            space,
            programAddress: TOKEN_PROGRAM_ADDRESS,
          }),
          getInitializeMint2Instruction({
            mint: mint.address,
            decimals: HELLER_DECIMALS,
            mintAuthority: team.address,
          }),
          getCreateAssociatedTokenIdempotentInstruction({
            payer: team,
            ata: reserve,
            owner: team.address,
            mint: mint.address,
          }),
          getMintToInstruction({
            mint: mint.address,
            token: reserve,
            mintAuthority: team,
            amount: SUPPLY,
          }),
          // From here on nobody can ever mint HELLER again.
          getSetAuthorityInstruction({
            owned: mint.address,
            owner: team,
            authorityType: AuthorityType.MintTokens,
            newAuthority: null,
          }),
          openBank,
          move(vault, VAULT),
          move(faucet, FAUCET),
        ],
        m,
      ),
  );
  const signed = await signTransactionMessageWithSigners(message);
  assertIsFullySignedTransaction(signed);
  const signature = getSignatureFromTransaction(signed);
  await rpc
    .sendTransaction(getBase64EncodedWireTransaction(signed), {
      encoding: "base64",
      preflightCommitment: "confirmed",
    })
    .send();
  // Solana drops a transaction after about a minute.
  const deadline = Date.now() + 60_000;
  for (;;) {
    const { value } = await rpc.getSignatureStatuses([signature]).send();
    if (value[0]?.err) throw new Error(`the transaction failed: ${signature}`);
    if (value[0]?.confirmationStatus && value[0].confirmationStatus !== "processed") break;
    if (Date.now() > deadline) throw new Error(`not confirmed in time: ${signature}`);
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  console.log(`opened the bank: ${signature}`);
  opened = await fetchEncodedAccount(rpc, bank, { commitment: "confirmed" });
}

if (!opened.exists) throw new Error("the bank did not appear");
const { mint } = decodeBank(opened).data;
const [inVault, inFaucet] = await Promise.all(
  [vault, faucet].map(async (account) => (await fetchToken(rpc, account)).data.amount),
);
console.log(`HELLER mint  ${mint}`);
console.log(`vault        ${vault}  ${coins(inVault)}`);
console.log(`faucet       ${faucet}  ${coins(inFaucet)}`);
