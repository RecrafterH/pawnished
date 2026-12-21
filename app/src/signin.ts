import {
  getTransactionDecoder,
  getTransactionEncoder,
  type Address,
  type TransactionModifyingSigner,
} from "@solana/kit";
import type Privy from "@privy-io/js-sdk-core";

/**
 * Signing in with an e-mail address, for a wallet that outlasts this browser.
 * Privy keeps that wallet and hands it to whoever proves the address is
 * theirs with a code. It signs once when a run starts, like any wallet the
 * player brings; the moves are still signed by the page's own key.
 *
 * A build without an app id offers no sign-in, and everyone plays as a guest.
 */
const APP_ID: string | undefined = import.meta.env.VITE_PRIVY_APP_ID;
const CLIENT_ID: string | undefined = import.meta.env.VITE_PRIVY_CLIENT_ID;
export const canSignIn = !!APP_ID;

/** Set while the player is signed in, so the next visit knows to look for them. */
const SIGNED_IN = "pawnished.signedIn";

export type SignedIn = { email: string; wallet: TransactionModifyingSigner };

/** A transaction as a wallet hands it back. */
type Signed = Awaited<ReturnType<TransactionModifyingSigner["modifyAndSignTransactions"]>>[number];

/** The address the player is signed in with right now, if they are. */
let current: string | undefined;
export const signedInAs = (): string | undefined => current;

type Kit = typeof import("@privy-io/js-sdk-core");
type User = Parameters<Kit["getUserEmbeddedSolanaWallet"]>[0];
/** How long Privy gets to bring a player back when the page opens. */
const RESUME_MS = 5_000;
/** How long the frame Privy's wallets live in gets to load before signing in gives up. */
const LOAD_MS = 20_000;
let ready: Promise<{ kit: Kit; privy: Privy }> | undefined;

/**
 * Loads Privy's kit and the hidden frame its wallets sign in. Only once, and
 * only when someone signs in: a guest never downloads it.
 */
function privy(): Promise<{ kit: Kit; privy: Privy }> {
  ready ??= (async () => {
    const kit = await import("@privy-io/js-sdk-core");
    const privy = new kit.default({
      appId: APP_ID!,
      clientId: CLIENT_ID || undefined,
      storage: new kit.LocalStorage(),
    });
    const frame = document.createElement("iframe");
    // Out of sight, but not `hidden`: a frame that is not displayed is never
    // loaded, and signing in would wait for it for ever.
    frame.style.cssText =
      "position:fixed;left:-10px;top:-10px;width:1px;height:1px;border:0;opacity:0;pointer-events:none";
    frame.tabIndex = -1;
    frame.setAttribute("aria-hidden", "true");
    frame.src = privy.embeddedWallet.getURL();
    const origin = new URL(frame.src).origin;
    const loaded = new Promise((resolve) =>
      frame.addEventListener("load", resolve, { once: true }),
    );
    document.body.append(frame);
    let timer: ReturnType<typeof setTimeout> | undefined;
    const late = new Promise<false>((resolve) => (timer = setTimeout(resolve, LOAD_MS, false)));
    const came = await Promise.race([loaded.then(() => true), late]);
    clearTimeout(timer);
    if (!came) {
      // Gone, so that the next try starts afresh instead of waiting on this one.
      frame.remove();
      ready = undefined;
      throw new Error("The sign-in frame did not load.");
    }
    privy.setMessagePoster({
      postMessage: (message, target, transfer) =>
        frame.contentWindow!.postMessage(message, target, transfer ? [transfer] : undefined),
      reload: () => (frame.src = frame.src),
    });
    // Only the frame's own answers are passed on.
    window.addEventListener("message", (event) => {
      if (event.origin === origin) privy.embeddedWallet.onMessage(event.data);
    });
    await privy.initialize();
    return { kit, privy };
  })();
  return ready;
}

/** The signed-in user's wallet on Solana, made the first time they need one. */
async function walletOf(
  { kit, privy }: { kit: Kit; privy: Privy },
  user: User,
): Promise<TransactionModifyingSigner> {
  const account =
    kit.getUserEmbeddedSolanaWallet(user) ??
    (await privy.embeddedWallet.createSolanaWallet()).wallet;
  const { entropyId, entropyIdVerifier } = kit.getEntropyDetailsFromAccount(account);
  const provider = await privy.embeddedWallet.getSolanaProvider(
    account,
    entropyId,
    entropyIdVerifier,
  );
  const address = account.address as Address;
  return {
    address,
    // The wallet signs the transaction as it is sent, and only its own
    // signature is taken from what comes back.
    modifyAndSignTransactions: (transactions) =>
      Promise.all(
        transactions.map(async (transaction) => {
          const wire = new Uint8Array(getTransactionEncoder().encode(transaction));
          const { signedTransaction } = await provider.request({
            method: "signTransaction",
            params: { transaction: wire },
          });
          const signature = getTransactionDecoder().decode(signedTransaction).signatures[address];
          if (!signature) throw new Error("The wallet did not sign.");
          const signatures = Object.freeze({ ...transaction.signatures, [address]: signature });
          // The message is untouched, so it is as valid to send as it was.
          return Object.freeze({ ...transaction, signatures }) as Signed;
        }),
      ),
  };
}

function emailOf(user: User): string {
  const account = user?.linked_accounts.find((account) => account.type === "email");
  return account?.type === "email" ? account.address : "";
}

/** Sends a code to that address. */
export async function sendCode(email: string): Promise<void> {
  await (await privy()).privy.auth.email.sendCode(email);
}

/** Signs in whoever knows the code that was sent to that address. */
export async function signIn(email: string, code: string): Promise<SignedIn> {
  const loaded = await privy();
  const { user } = await loaded.privy.auth.email.loginWithCode(email, code);
  const wallet = await walletOf(loaded, user);
  localStorage.setItem(SIGNED_IN, "1");
  current = email;
  return { email, wallet };
}

/**
 * Whoever signed in on an earlier visit, if Privy still knows them. Should
 * Privy take its time over the answer, the game does not wait for it: the
 * player starts as a guest and can sign in again.
 */
export function signedIn(): Promise<SignedIn | undefined> {
  if (!canSignIn || !localStorage.getItem(SIGNED_IN)) return Promise.resolve(undefined);
  const late = new Promise<undefined>((resolve) => setTimeout(resolve, RESUME_MS));
  return Promise.race([resume(), late]).then((signed) => {
    current = signed?.email;
    return signed;
  });
}

async function resume(): Promise<SignedIn | undefined> {
  try {
    const loaded = await privy();
    const { user } = await loaded.privy.user.get();
    return { email: emailOf(user), wallet: await walletOf(loaded, user) };
  } catch (error) {
    // Signed out elsewhere, or the session ran out: a guest again.
    console.warn(error);
    localStorage.removeItem(SIGNED_IN);
    return undefined;
  }
}

/** Signs out, so the next visit starts as a guest again. */
export async function signOut(): Promise<void> {
  localStorage.removeItem(SIGNED_IN);
  current = undefined;
  await (await privy()).privy.auth.logout();
}
