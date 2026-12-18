import { getPawnishedErrorMessage, type PawnishedError } from "../generated";

/** A transaction our program turned down, with the program's own reason. */
export class Refused extends Error {
  constructor(readonly code: PawnishedError) {
    super(getPawnishedErrorMessage(code));
  }
}

/** Anchor numbers a program's own errors from here. */
const FIRST_OWN_ERROR = 6000;

/**
 * Turns a failed send into `Refused` when it was the program that said no.
 * Rollup and payer both report that as "custom program error: 0x…".
 */
export function refusal(error: unknown): Refused | undefined {
  const bag = error as { message?: string; context?: unknown };
  const text = `${bag.message} ${JSON.stringify(bag.context)}`;
  const hex = /custom program error: 0x([0-9a-f]+)/i.exec(text)?.[1];
  const code = hex === undefined ? NaN : parseInt(hex, 16);
  return code >= FIRST_OWN_ERROR ? new Refused(code as PawnishedError) : undefined;
}
