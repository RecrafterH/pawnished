import { owing } from "./chain/contracts";
import { explorer } from "./chain/endpoints";
import { GEAR, wear } from "./chain/gear";
import { coins } from "./chain/heller";
import { profitOf, ranked, type WalletRecord } from "./chain/records";
import type { Session } from "./chain/session";
import type { Gear, Hero } from "./generated";
import { element, takeKeys } from "./hud";
import { DEBTORS } from "./heroes";
import { askToSignIn } from "./account";
import { canSignIn } from "./signin";

/** Lays the title over the page until the player goes in, and returns it. */
/** Where it is kept that this browser has been through the title: it is shown once. */
export const BEEN_KEY = "pawnished.been";

export function showTitle(): HTMLElement {
  const title = element("title");
  const enter = () => {
    title.hidden = true;
    localStorage.setItem(BEEN_KEY, "1");
  };
  title.hidden = false;
  element("play").addEventListener("click", enter);
  const signIn = element("title-signin");
  signIn.hidden = !canSignIn;
  signIn.addEventListener("click", () => {
    enter();
    askToSignIn();
  });
  element("title-wallet").addEventListener("click", () => {
    enter();
    askToSignIn("wallet");
  });
  takeKeys(title, (key) => {
    if (key === "Enter" || key === " ") enter();
  });
  return title;
}

/** One place in the book: a picture, a name and a line under it. */
function place(picture: string, name: string, line: string, held: boolean, link?: string) {
  const figure = document.createElement(link ? "a" : "figure");
  figure.className = held ? "place" : "place empty";
  if (link) Object.assign(figure, { href: link, target: "_blank", rel: "noopener" });
  const image = document.createElement("img");
  [image.src, image.alt] = [picture, ""];
  const [title, text] = [document.createElement("b"), document.createElement("span")];
  [title.textContent, text.textContent] = [name, line];
  figure.append(image, title, text);
  return figure;
}

/**
 * Fills the Pawn Book in: every pawn ticket there is, with the ones the
 * wallet holds shown and the ones it held once marked, and the eight
 * heirlooms with how far each debtor has paid theirs off.
 */
function fillBook(session: Session): void {
  const kinds = Object.keys(GEAR).map(Number) as Exclude<Gear, Gear.None>[];
  let held = 0;
  const tickets = kinds.map((gear) => {
    const { name, file, does, from, rarity } = GEAR[gear];
    const mine = session.tickets.filter((ticket) => ticket.gear === gear);
    // Of several arms the one with the most left in it is shown.
    const [first] = mine.sort((a, b) => (b.charges?.left ?? 0) - (a.charges?.left ?? 0));
    if (first) held += 1;
    const count = mine.length > 1 ? ` · ${mine.length} of them` : "";
    const left = wear(gear, first?.charges?.left);
    const once = !first && session.once.includes(gear);
    const ticket = place(
      `/assets/tickets/${file}.png`,
      name,
      first
        ? `${does}${left ? ` ${left.says}.` : ""}${count}`
        : once
          ? "Carried out once, and sold or scrapped since."
          : from,
      !!first,
      first && explorer(first.mint),
    );
    // One the wallet holds sits in the frame of its rarity.
    if (first) ticket.dataset.rarity = rarity;
    ticket.classList.toggle("spent", first?.charges?.left === 0);
    ticket.classList.toggle("once", once);
    return ticket;
  });
  element("book-tickets").replaceChildren(...tickets);
  element("book-held").textContent = `${held} of ${kinds.length} in your wallet`;

  const heroes = Object.keys(DEBTORS).map(Number) as Hero[];
  let redeemed = 0;
  const heirlooms = heroes.map((hero) => {
    const { name, heirloom } = DEBTORS[hero];
    const standing = session.standings?.[hero];
    const back = !!standing?.opened && owing(standing) === 0n;
    if (back) redeemed += 1;
    const line = back
      ? heirloom.back
      : standing?.opened
        ? `${name} has paid ${coins(standing.repaid)} of ${coins(standing.debt)}.`
        : `With the Usurer. ${name} has not been down yet.`;
    return place(`/assets/heirlooms/${heirloom.file}_64.png`, heirloom.name, line, back);
  });
  element("book-heirlooms").replaceChildren(...heirlooms);
  element("book-redeemed").textContent = `${redeemed} of ${heroes.length} redeemed`;
}

/** How many wallets each ranking names. */
const PLACES = 5;

/** One ranking: who, and the HELLER they stand there with. The player's own line stands out. */
function rank(session: Session, list: HTMLElement, score: (record: WalletRecord) => bigint): void {
  const lines = ranked(session.records, score, PLACES).map(({ wallet, score: stands }) => {
    const line = document.createElement("li");
    const mine = session.isMe(wallet);
    line.classList.toggle("mine", mine);
    const who = document.createElement("span");
    who.textContent = mine ? "You" : `${wallet.slice(0, 4)}…${wallet.slice(-4)}`;
    const sum = document.createElement("b");
    sum.textContent = `${coins(stands)} HELLER`;
    line.append(who, sum);
    return line;
  });
  if (lines.length === 0) {
    const nobody = document.createElement("li");
    nobody.textContent = "Nobody yet.";
    lines.push(nobody);
  }
  list.replaceChildren(...lines);
}

/** Fills in the wallet's own record and the rankings from what the session last read. */
function fillStandings(session: Session): void {
  const record = session.record();
  const profit = record ? profitOf(record) : 0n;
  // The wallet's own record, a figure to a tile.
  const tile = (about: string, figure: string | number) => {
    const made = document.createElement("p");
    const [big, small] = [document.createElement("b"), document.createElement("span")];
    [big.textContent, small.textContent] = [String(figure), about];
    made.append(big, small);
    return made;
  };
  const tiles = record
    ? [
        tile("Runs", record.runs),
        tile("Walked out", record.escapes),
        tile("Collected", record.collected),
        tile("HELLER", `${profit < 0n ? "▼" : "▲"} ${coins(profit < 0n ? -profit : profit)}`),
      ]
    : ["No run behind you yet."];
  element("book-record").replaceChildren(...tiles);
  rank(session, element("book-profit"), profitOf);
  rank(session, element("book-loans"), (record) => record.biggestLoan);
}

/**
 * Opens the Pawn Book from the square on B or its button, and shuts it on
 * B, Esc or its own. It is filled in as it opens, from what the session
 * last saw of the wallet.
 */
export function showBook(session: Session): void {
  const book = element("book");
  const open = () => {
    // Only from the square: down below the book would hide the run.
    if (session.inRun()) return;
    fillBook(session);
    fillStandings(session);
    book.hidden = false;
    // The rankings are read as the book opens, and written in when they are there.
    session.readRecords().then(() => fillStandings(session), console.error);
  };
  const shut = () => {
    book.hidden = true;
  };
  element("book-open").addEventListener("click", open);
  element("book-shut").addEventListener("click", shut);
  takeKeys(book, (key) => {
    if (key === "Escape" || key.toLowerCase() === "b") shut();
  });
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (!repeat && key.toLowerCase() === "b") open();
  });
}
