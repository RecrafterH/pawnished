import { createSignerFromKeyPair, generateKeyPair, type KeyPairSigner } from "@solana/kit";

const DATABASE = "pawnbound";
const STORE = "keys";
const KEY = "player";

function request<T>(asked: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    asked.onsuccess = () => resolve(asked.result);
    asked.onerror = () => reject(asked.error);
  });
}

/**
 * The player's key for this browser. It is made here and kept in IndexedDB
 * as a key the page can sign with but never read, so no script can copy it.
 * It holds no SOL: all it does is say which hero a move belongs to.
 */
export async function playerWallet(): Promise<KeyPairSigner> {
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
