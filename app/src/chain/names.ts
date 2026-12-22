import {
  getAddressEncoder,
  type Address,
  type Rpc,
  type SolanaRpcApi,
  type TransactionSigner,
} from "@solana/kit";
import {
  fetchAllMaybeProfile,
  fetchMaybeNameClaim,
  findClaimPda,
  findProfilePda,
  getSetNameInstructionAsync,
  NAME_MAX,
  NAME_MIN,
} from "../generated";
import { each } from "./solana";

/** What a wallet is called until it takes a name: a word and four digits of its own. */
export function nameless(wallet: Address, guest = false): string {
  const [high, low] = getAddressEncoder().encode(wallet);
  return `${guest ? "Guest" : "Debtor"} ${1000 + (((high << 8) | low) % 9000)}`;
}

/** Words nobody is shown as, and the ones that would pass for the house or for a default name. */
const BARRED = ["fuck", "shit", "cunt", "nigg", "fagg", "rape", "nazi", "hitler", "bitch", "whore"];
const RESERVED = /^(guest|debtor|usurer|merchant|admin|pawnished)/;
const PLAIN: Record<string, string> = { 0: "o", 1: "i", 3: "e", 4: "a", 5: "s", 7: "t" };

/** Whether a name is one to show. The program takes any letters, so the page looks at the word. */
function decent(name: string): boolean {
  const read = name.toLowerCase().replace(/[_0-9]/g, (sign) => PLAIN[sign] ?? "");
  return !BARRED.some((word) => read.includes(word)) && !RESERVED.test(name.toLowerCase());
}

/** The name has an owner already. */
export class Taken extends Error {
  constructor(why = "That name is taken.") {
    super(why);
  }
}

/** Why a name cannot be taken, if it cannot. */
export function nameFault(name: string): string | undefined {
  if (name.length < NAME_MIN || name.length > NAME_MAX || !/^[A-Za-z0-9_]+$/.test(name)) {
    return `A name has ${NAME_MIN} to ${NAME_MAX} letters, digits or underscores.`;
  }
  return decent(name) ? undefined : "Not that one. Pick another name.";
}

/**
 * The names wallets have taken. They are read from Solana once and kept:
 * a figure in a room is named every frame, and must not ask every frame.
 */
export class Names {
  private readonly taken = new Map<Address, string>();
  private readonly asked = new Set<Address>();

  constructor(private readonly rpc: Rpc<SolanaRpcApi>) {}

  /**
   * What to call a wallet: the name it took if that is one to show, and
   * its number otherwise. One that has not been looked up yet is, for the
   * next time.
   */
  of(wallet: Address): string {
    if (!this.asked.has(wallet)) void this.learn([wallet]).catch(console.warn);
    const name = this.taken.get(wallet);
    return name !== undefined && decent(name) ? name : nameless(wallet);
  }

  /** Looks up the names of wallets that were not looked up before. */
  async learn(wallets: Address[]): Promise<void> {
    const fresh = [...new Set(wallets)].filter((wallet) => !this.asked.has(wallet));
    if (fresh.length === 0) return;
    fresh.forEach((wallet) => this.asked.add(wallet));
    try {
      const at = await Promise.all(fresh.map((wallet) => findProfilePda({ wallet })));
      const profiles = await each(
        at.map(([address]) => address),
        (some) => fetchAllMaybeProfile(this.rpc, some, { commitment: "confirmed" }),
      );
      for (const profile of profiles) {
        if (profile.exists) this.taken.set(profile.data.wallet, profile.data.name);
      }
    } catch (error) {
      // Asked again the next time they are named.
      fresh.forEach((wallet) => this.asked.delete(wallet));
      throw error;
    }
  }

  /** Whether another wallet has a name already, in whatever case. */
  async isTaken(name: string): Promise<boolean> {
    const [claim] = await findClaimPda({ name: name.toLowerCase() });
    return (await fetchMaybeNameClaim(this.rpc, claim, { commitment: "confirmed" })).exists;
  }

  /** Takes a name for a wallet, and gives up the one it had. */
  async take(payer: TransactionSigner, wallet: TransactionSigner, name: string) {
    const had = this.taken.get(wallet.address);
    const [claim] = await findClaimPda({ name: name.toLowerCase() });
    if (had === undefined) return getSetNameInstructionAsync({ payer, wallet, claim, name });
    const [givenUp] = await findClaimPda({ name: had.toLowerCase() });
    const old = await fetchMaybeNameClaim(this.rpc, givenUp, { commitment: "confirmed" });
    if (!old.exists) throw new Error("The name you had could not be read. Try again.");
    const refund = old.data.payer;
    return getSetNameInstructionAsync({ payer, wallet, claim, givenUp, refund, name });
  }

  /** Notes a name the page has just seen a wallet take. */
  note(wallet: Address, name: string): void {
    this.asked.add(wallet);
    this.taken.set(wallet, name);
  }
}
