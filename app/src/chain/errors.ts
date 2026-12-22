import { isSolanaError } from "@solana/kit";

import { type PawnishedError } from "../generated";
import { REASONS } from "../generated/reasons";

/** A transaction our program turned down, with the program's own reason. */
export class Refused extends Error {
  constructor(readonly code: PawnishedError) {
    super(REASONS[code] ?? "The program turned that down.");
  }
}

/** Anchor numbers a program's own errors from here. */
const FIRST_OWN_ERROR = 6000;

/**
 * Turns a failed send into `Refused` when it was the program that said no.
 * Rollup and payer both report that as "custom program error: 0x…" when it
 * is turned down before it is sent, and the payer as `"Custom":…` when it
 * went out and lost a race on the chain.
 */
export function refusal(error: unknown): Refused | undefined {
  const bag = error as { message?: string; context?: unknown };
  // What a failed send carries has big numbers in it, which JSON has no way to write.
  const plain = (_: string, value: unknown) => (typeof value === "bigint" ? `${value}` : value);
  const text = `${bag.message} ${JSON.stringify(bag.context, plain)}`;
  const hex = /custom program error: 0x([0-9a-f]+)/i.exec(text)?.[1];
  const landed = /"Custom":(\d+)/.exec(text)?.[1];
  const code = hex !== undefined ? parseInt(hex, 16) : landed !== undefined ? Number(landed) : NaN;
  return code >= FIRST_OWN_ERROR ? new Refused(code as PawnishedError) : undefined;
}

/**
 * What to tell the player when something did not go through. The program's
 * reasons and the page's own are written for them. What a wallet or the
 * network answers is not, so it is put into the game's words.
 */
export function inWords(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  if (error instanceof Refused) return text;
  if (/reject|denied|declin|cancel/i.test(text)) return "Cancelled. Nothing was sent.";
  if (isSolanaError(error)) return "Solana did not take that. Try once more.";
  // What a browser says when a request never got out.
  if (error instanceof TypeError) return "The network did not answer. Try once more.";
  // A request the page stopped waiting for.
  if (error instanceof DOMException && error.name === "TimeoutError") {
    return "Solana did not answer in time. Try once more.";
  }
  return text;
}
