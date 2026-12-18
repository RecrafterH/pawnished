import {
  createSignerFromKeyPair,
  generateKeyPair,
  type KeyPairSigner,
  type TransactionModifyingSigner,
} from "@solana/kit";
import { createTransactionSignerFromWalletAccount } from "@solana/wallet-account-signer";
import { getWallets } from "@wallet-standard/app";
import type { Wallet } from "@wallet-standard/base";
import {
  StandardConnect,
  StandardDisconnect,
  type StandardConnectFeature,
  type StandardDisconnectFeature,
} from "@wallet-standard/features";
import { getOrCreateUiWalletAccountForStandardWalletAccount_DO_NOT_USE_OR_YOU_WILL_BE_FIRED as uiAccount } from "@wallet-standard/ui-registry";

const DATABASE = "pawnished";
const STORE = "keys";
const KEY = "player";

function request<T>(asked: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    asked.onsuccess = () => resolve(asked.result);
    asked.onerror = () => reject(asked.error);
  });
}

/**
 * The page's own key for this browser. It is made here and kept in IndexedDB
 * as a key the page can sign with but never read, so no script can copy it.
 * It holds no SOL. It plays the hero, and for a guest it is the wallet too.
 */
export async function pageKey(): Promise<KeyPairSigner> {
  const opening = indexedDB.open(DATABASE, 1);
  opening.onupgradeneeded = () => opening.result.createObjectStore(STORE);
  const database = await request(opening);
  const kept = () => database.transaction(STORE, "readwrite").objectStore(STORE);

  let keys = (await request(kept().get(KEY))) as CryptoKeyPair | undefined;
  if (!keys) {
    keys = await generateKeyPair();
    await request(kept().put(keys, KEY));
  }
  database.close();
  return createSignerFromKeyPair(keys);
}

/** The game is on devnet, and a wallet is only asked to sign for that. */
const CHAIN = "solana:devnet";
const SIGN_TRANSACTION = "solana:signTransaction";
/** How long a wallet gets to let us back in when the page opens. */
const RECONNECT_MS = 2_000;
/** Where the name of the wallet the player last connected is kept. */
const WALLET_KEY = "pawnished.wallet";

/** The wallets in this browser that can sign for the game. */
export function wallets(): Wallet[] {
  return getWallets()
    .get()
    .filter(
      ({ chains, features }) =>
        chains.includes(CHAIN) && StandardConnect in features && SIGN_TRANSACTION in features,
    );
}

/**
 * Asks a wallet for an account to play with. With `silent` it asks nothing
 * new of the player, and finds an account only if they agreed before.
 */
export async function connect(wallet: Wallet, silent = false): Promise<TransactionModifyingSigner> {
  const { connect } = (wallet.features as StandardConnectFeature)[StandardConnect];
  const { accounts } = await connect({ silent });
  const account = accounts.find(({ chains }) => chains.includes(CHAIN));
  if (!account) throw new Error(`${wallet.name} has no account for Solana's devnet.`);
  localStorage.setItem(WALLET_KEY, wallet.name);
  return createTransactionSignerFromWalletAccount(uiAccount(wallet, account), CHAIN);
}

/**
 * The wallet the player connected last time, if it still lets us in without
 * asking. A wallet that takes its time over the answer does not hold up the
 * game: the player starts as a guest and can connect again.
 */
export async function reconnect(): Promise<TransactionModifyingSigner | undefined> {
  const name = localStorage.getItem(WALLET_KEY);
  const wallet = wallets().find((wallet) => wallet.name === name);
  if (!wallet) return undefined;
  const late = new Promise<undefined>((resolve) => setTimeout(resolve, RECONNECT_MS));
  return Promise.race([connect(wallet, true).catch(() => undefined), late]);
}

/** Lets go of the wallet, so the next visit starts as a guest again. */
export async function disconnect(): Promise<void> {
  const name = localStorage.getItem(WALLET_KEY);
  localStorage.removeItem(WALLET_KEY);
  const features = wallets().find((wallet) => wallet.name === name)?.features;
  await (features as Partial<StandardDisconnectFeature>)?.[StandardDisconnect]?.disconnect();
}
