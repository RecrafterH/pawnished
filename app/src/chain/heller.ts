import {
  createSolanaRpc,
  fetchEncodedAccount,
  type Address,
  type TransactionSigner,
} from "@solana/kit";
import { decodeToken, findAssociatedTokenPda, TOKEN_PROGRAM_ADDRESS } from "@solana-program/token";
import {
  fetchBank,
  findBankPda,
  getClaimHellerInstructionAsync,
  H_E_L_L_E_R as HELLER,
} from "../generated";
import { SOLANA } from "./endpoints";

/** HELLER as the player reads it: whole coins, cents only when there are some. */
export const coins = (units: bigint) =>
  String(Math.round((Number(units) / Number(HELLER)) * 100) / 100);

/** HELLER on Solana: the game's mint and what a wallet holds of it. */
export class Heller {
  private readonly rpc = createSolanaRpc(SOLANA);

  private constructor(readonly mint: Address) {}

  /** Asks the game's bank which mint is HELLER. */
  static async find(): Promise<Heller> {
    const [bank] = await findBankPda();
    const { data } = await fetchBank(createSolanaRpc(SOLANA), bank);
    return new Heller(data.mint);
  }

  /** The token account a wallet keeps its HELLER in. */
  async accountOf(wallet: Address): Promise<Address> {
    const [account] = await findAssociatedTokenPda({
      owner: wallet,
      mint: this.mint,
      tokenProgram: TOKEN_PROGRAM_ADDRESS,
    });
    return account;
  }

  /** What a wallet holds, in units. A wallet without an account holds nothing. */
  async held(wallet: Address): Promise<bigint> {
    const account = await fetchEncodedAccount(this.rpc, await this.accountOf(wallet), {
      commitment: "confirmed",
    });
    return account.exists ? decodeToken(account).data.amount : 0n;
  }

  /** The faucet's hand-out to a wallet, paid for by `payer`. */
  claim(payer: TransactionSigner, wallet: Address) {
    return getClaimHellerInstructionAsync({ payer, wallet, mint: this.mint });
  }
}
