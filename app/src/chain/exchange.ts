import {
  fetchEncodedAccounts,
  getBase58Decoder,
  parseBase64RpcAccount,
  type Address,
  type Base58EncodedBytes,
  type Rpc,
  type SolanaRpcApi,
  type TransactionSigner,
} from "@solana/kit";
import { decodeToken, findAssociatedTokenPda } from "@solana-program/token";
import {
  decodeListing,
  EXCHANGE_FEE_PERCENT,
  fetchAllMaybeStub,
  fetchMaybeExchange,
  findChargesPda,
  findExchangePda,
  findStubPda,
  Gear,
  getBuyTicketInstructionAsync,
  getCancelListingInstruction,
  getListingSize,
  getListTicketInstructionAsync,
  getScrapTicketInstructionAsync,
  LISTING_DISCRIMINATOR,
  PAWNISHED_PROGRAM_ADDRESS,
  STUB_HOLD_SLOTS,
  type Sale,
} from "../generated";
import { GEAR, leftIn, NOBODY, TOKEN_2022, type Ticket } from "./gear";

/** A pawn ticket someone offers on the Pawn Exchange. */
export type Lot = {
  listing: Address;
  /** Whoever paid the listing's rent and gets it back. */
  payer: Address;
  seller: Address;
  mint: Address;
  gear: Ticket["gear"];
  /** What the buyer pays, the fee included. */
  price: bigint;
  /** The token account the ticket is in, and the stub's last wearer. */
  held: Address;
  wearer: Address;
  /** Whether a hero still wears it in a run: it is sold once they are home. */
  inRun: boolean;
  /** For an arm: what is left in it. The buyer gets it with exactly that. */
  left?: number;
};

/** What the Pawn Exchange remembers: its last sales, newest first, and what each kind went for last. */
export type Trade = { sales: Sale[]; lastPrice: bigint[] };

/** What a seller gets of a price: the rest is the exchange fee, which is burned. */
export const proceeds = (price: bigint) => price - (price * EXCHANGE_FEE_PERCENT) / 100n;

/** Asks for accounts a hundred at a time, which is all a node gives at once. */
async function each<T>(addresses: Address[], fetch: (some: Address[]) => Promise<T[]>) {
  const hundreds = [];
  for (let i = 0; i < addresses.length; i += 100) hundreds.push(addresses.slice(i, i + 100));
  return (await Promise.all(hundreds.map(fetch))).flat();
}

/** Where a wallet keeps a pawn ticket. */
async function heldBy(wallet: Address, mint: Address): Promise<Address> {
  const [held] = await findAssociatedTokenPda({ owner: wallet, mint, tokenProgram: TOKEN_2022 });
  return held;
}

/**
 * Every ticket that can be bought right now. A listing only counts while
 * its ticket is still in the seller's wallet and the listing may hand it
 * over: what was sold or given away elsewhere is left out, and so is an
 * arm with nothing left in it.
 */
export async function lots(rpc: Rpc<SolanaRpcApi>): Promise<Lot[]> {
  const found = await rpc
    .getProgramAccounts(PAWNISHED_PROGRAM_ADDRESS, {
      encoding: "base64",
      commitment: "confirmed",
      filters: [
        { dataSize: BigInt(getListingSize()) },
        {
          memcmp: {
            offset: 0n,
            bytes: getBase58Decoder().decode(LISTING_DISCRIMINATOR) as Base58EncodedBytes,
            encoding: "base58",
          },
        },
      ],
    })
    .send();
  const listings = found.map(({ pubkey, account }) =>
    decodeListing(parseBase64RpcAccount(pubkey, account)),
  );
  if (listings.length === 0) return [];

  const [places, stubs] = await Promise.all([
    Promise.all(listings.map(({ data }) => heldBy(data.seller, data.mint))),
    Promise.all(listings.map(({ data }) => findStubPda({ mint: data.mint }))),
  ]);
  const confirmed = { commitment: "confirmed" } as const;
  const [tokens, kept, slot] = await Promise.all([
    each(places, (some) => fetchEncodedAccounts(rpc, some, confirmed)),
    each(
      stubs.map(([stub]) => stub),
      (some) => fetchAllMaybeStub(rpc, some, confirmed),
    ),
    rpc.getSlot(confirmed).send(),
  ]);
  const arms = await Promise.all(
    listings.map(({ data }) =>
      GEAR[data.gear as Ticket["gear"]]?.arm
        ? findChargesPda({ mint: data.mint }).then(([record]) => record)
        : undefined,
    ),
  );
  const [wearers, charges] = await Promise.all([
    each(
      kept.map((stub) => (stub.exists ? stub.data.wearer : NOBODY)),
      (some) => fetchEncodedAccounts(rpc, some, confirmed),
    ),
    leftIn(
      rpc,
      arms.filter((record) => record !== undefined),
    ),
  ]);
  return listings.flatMap(({ address: listing, data }, i) => {
    const [token, stub] = [tokens[i], kept[i]];
    if (!token.exists || !stub.exists || data.gear === Gear.None) return [];
    const left = arms[i] && (charges.get(arms[i]) ?? 0);
    if (left === 0) return [];
    const { amount, delegate } = decodeToken(token).data;
    const allowed = delegate.__option === "Some" && delegate.value === listing;
    if (amount !== 1n || !allowed) return [];
    const { wearer, wornAtSlot } = stub.data;
    return {
      listing,
      payer: data.payer,
      seller: data.seller,
      mint: data.mint,
      gear: data.gear as Ticket["gear"],
      price: data.price,
      held: places[i],
      wearer,
      inRun: wearer !== NOBODY && wearers[i].exists && slot <= wornAtSlot + STUB_HOLD_SLOTS,
      left,
    };
  });
}

/** The Pawn Exchange's own record. Before the first listing there is none. */
export async function trade(rpc: Rpc<SolanaRpcApi>): Promise<Trade> {
  const [address] = await findExchangePda();
  const exchange = await fetchMaybeExchange(rpc, address, { commitment: "confirmed" });
  if (!exchange.exists) return { sales: [], lastPrice: [] };
  const { sales, sold, lastPrice } = exchange.data;
  // The newest is written over the oldest, so the list goes round.
  const count = Math.min(Number(sold), sales.length);
  const newestFirst = Array.from(
    { length: count },
    (_, i) => sales[(Number(sold) - 1 - i) % sales.length],
  );
  return { sales: newestFirst, lastPrice };
}

/** Offers a ticket of the wallet's for a price. */
export const list = (
  payer: TransactionSigner,
  seller: TransactionSigner,
  ticket: Ticket,
  price: bigint,
) =>
  getListTicketInstructionAsync({
    payer,
    seller,
    mint: ticket.mint,
    ticket: ticket.held,
    tokenProgram: TOKEN_2022,
    price,
  });

/** Takes the wallet's own lot down again. */
export const cancel = (seller: TransactionSigner, lot: Lot) =>
  getCancelListingInstruction({
    seller,
    payer: lot.payer,
    listing: lot.listing,
    ticket: lot.held,
    tokenProgram: TOKEN_2022,
  });

/** Buys a lot at the price it showed, with what it showed left in it. */
export const buy = (
  payer: TransactionSigner,
  buyer: TransactionSigner,
  lot: Lot,
  heller: Address,
  buyerHeller: Address,
) =>
  getBuyTicketInstructionAsync({
    payer,
    buyer,
    seller: lot.seller,
    listedBy: lot.payer,
    mint: lot.mint,
    wearer: lot.wearer,
    ticket: lot.held,
    heller,
    buyerHeller,
    ticketProgram: TOKEN_2022,
    price: lot.price,
    left: lot.left ?? 0,
  });

/** Sells an arm with nothing left in it to the Merchant for its iron. */
export const scrap = (wallet: TransactionSigner, ticket: Ticket, walletHeller: Address) =>
  getScrapTicketInstructionAsync({
    wallet,
    mint: ticket.mint,
    ticket: ticket.held,
    wearer: ticket.wearer,
    walletHeller,
    ticketProgram: TOKEN_2022,
  });
