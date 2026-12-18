import { owing } from "./chain/contracts";
import { explorer } from "./chain/endpoints";
import { GEAR } from "./chain/gear";
import { coins } from "./chain/heller";
import type { Session } from "./chain/session";
import type { Gear, Hero } from "./generated";
import { element, takeKeys } from "./hud";
import { DEBTORS } from "./heroes";

/** Lays the title over the page until the player goes in, and returns it. */
export function showTitle(): HTMLElement {
  const title = element("title");
  const enter = () => {
    title.hidden = true;
  };
  title.hidden = false;
  element("play").addEventListener("click", enter);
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
 * wallet holds shown, and the eight heirlooms with how far each debtor has
 * paid theirs off.
 */
function fillBook(session: Session): void {
  const kinds = Object.keys(GEAR).map(Number) as Exclude<Gear, Gear.None>[];
  let held = 0;
  const tickets = kinds.map((gear) => {
    const { name, file, does, from } = GEAR[gear];
    const mine = session.tickets.filter((ticket) => ticket.gear === gear);
    const [first] = mine;
    if (first) held += 1;
    const count = mine.length > 1 ? ` · ${mine.length} of them` : "";
    return place(
      `/assets/tickets/${file}.png`,
      name,
      first ? `${does}${count}` : from,
      !!first,
      first && explorer(first.mint),
    );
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
    book.hidden = false;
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
