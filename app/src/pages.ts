import { owing } from "./chain/contracts";
import { explorer } from "./chain/endpoints";
import { GEAR, wear, wearsDown } from "./chain/gear";
import { coins } from "./chain/heller";
import { profitOf, ranked, type WalletRecord } from "./chain/records";
import { PURSE, type Session } from "./chain/session";
import type { Gear, Hero } from "./generated";
import {
  BOUNTY_CAP_PERCENT,
  BOUNTY_PERCENT,
  CALL_IN_PERCENT,
  CUT_PERCENT,
  ERRAND_REFUND_PERCENT,
  EXCHANGE_FEE_PERCENT,
  GATE_SALE_PERCENT,
  HOUND_WAVES,
  KEPT_ON_DEATH_PERCENT,
  LATE_TOLL_PERCENT,
  LIQUIDATION_PERCENT,
  LOAN_FEE_PERCENT,
  LONG_RUN_SECONDS,
  RUN_SECONDS,
  SOLO_TOLL_PERCENT,
  TOLL_CAP_PERCENT,
  TOLL_END_PERCENT,
  TOLL_START_PERCENT,
} from "./generated";
import { BOUNTY_KEY, element, takeKeys } from "./hud";
import { DEBTORS } from "./heroes";
import { askToSignIn } from "./account";
import { TOUCHED } from "./touch";
import { canSignIn } from "./signin";

/** Where it is kept that this browser has been through the title: it is shown once. */
export const BEEN_KEY = "pawnished.been";

/** Lays the title over the page until the player goes in, and returns it. */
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
    const { name, file, does, brief, from, rarity, arm } = GEAR[gear];
    const mine = session.tickets.filter((ticket) => ticket.gear === gear);
    // Of several arms the one with the most left in it is shown.
    const [first] = mine.sort((a, b) => (b.charges?.left ?? 0) - (a.charges?.left ?? 0));
    if (first) held += 1;
    const count = mine.length > 1 ? ` · ${mine.length} of them` : "";
    const left = wear(gear, first?.charges?.left);
    const once = !first && session.once.includes(gear);
    // A ticket held says in a few words what it does, and an arm how much is
    // left in it. The whole of it is there to hover over.
    const inIt = first?.charges?.left;
    const charges =
      !arm || inIt === undefined ? "" : inIt === 0 ? " · Spent" : ` · ${inIt}/${arm.holds}`;
    const ticket = place(
      `/assets/tickets/${file}.png`,
      name,
      first
        ? `${brief}${charges}${count}`
        : once
          ? "Carried out once, and sold or scrapped since."
          : from,
      !!first,
      first && explorer(first.mint),
    );
    // One the wallet holds sits in the frame of its rarity.
    if (first) {
      ticket.dataset.rarity = rarity;
      ticket.title = !left
        ? does
        : inIt === 0
          ? `${does} This one is spent.`
          : `${does} ${left.says}. ${wearsDown(gear)}`;
    }
    ticket.classList.toggle("spent", inIt === 0);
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
    who.textContent = mine ? "You" : session.names.of(wallet);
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
        tile(
          "Net over all runs",
          `${profit < 0n ? "▼" : "▲"} ${coins(profit < 0n ? -profit : profit)}`,
        ),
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
    // So are the names of the wallets in them.
    session
      .readRecords()
      .then(() => {
        fillStandings(session);
        return session.names.learn(session.records.map((record) => record.wallet));
      })
      .then(() => fillStandings(session), console.error);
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

/** A share of the purse, in HELLER. */
const ofPurse = (percent: bigint) => coins((PURSE * percent) / 100n);

/**
 * The rules a player asks about after a first run, a short entry each.
 * Every figure is read from the program's own constants.
 */
const RULES: [title: string, text: string][] = [
  [
    "The purse",
    `Every run stakes a purse of ${coins(PURSE)} HELLER. Fall, or be inside when the gate shuts, and you keep at most ${ofPurse(KEPT_ON_DEATH_PERCENT)} of it. What you made below is lost with you.`,
  ],
  [
    "The gate and the toll",
    `The gate opens part way through the run. With others the toll starts at ${ofPurse(TOLL_START_PERCENT)} and falls to ${ofPurse(TOLL_END_PERCENT)} HELLER by the time the run is up; alone it is ${SOLO_TOLL_PERCENT}% of that. It never takes more than ${TOLL_CAP_PERCENT}% of what you made below, and never touches your purse: whoever made something takes some of it home. Bots, imps and thieves come right up to the gate, and in overtime the hounds charge whoever stands at it, so waiting there has its price.`,
  ],
  [
    "Loans",
    `The Usurer's stall lends on the spot, for a fee of ${LOAN_FEE_PERCENT}%. Borrowed coin makes every kill pay more. Interest runs until the gate opens. Then he calls the loans in, and a debt doubles about every ${(RUN_SECONDS * CALL_IN_PERCENT) / 100n} seconds in a short run (every ${CALL_IN_PERCENT}% of the run).`,
  ],
  [
    "Liquidation",
    `When your debt reaches ${LIQUIDATION_PERCENT}% of what you carry, the Usurer settles it out of what you carry: he takes at most ${LIQUIDATION_PERCENT}% of it and writes off the rest. Then he comes for you in person, and you fall if he reaches you. ${TOUCHED ? "The Coins button" : "Q"} throws coins in his way to slow him.`,
  ],
  [
    "Bounties",
    `In rooms of four and eight, ${BOUNTY_KEY} and a second ${BOUNTY_KEY} within three seconds put ${ofPurse(BOUNTY_PERCENT)} HELLER on the head of the rival your screen names, at most ${ofPurse(BOUNTY_CAP_PERCENT)} on one. Whoever strikes them down takes it; if nobody does, it goes to the house. Fall to a rival, and you can put one on their head from where you lie. Once you borrow from the Usurer, there are none for you for the rest of the run.`,
  ],
  [
    "Goods and prices",
    `Monsters leave dust, plate and feathers. Their prices move every few seconds, and every sale presses a price down for everyone. The Merchant pays the price of the moment; at the gate the Tollkeeper buys what is left for ${GATE_SALE_PERCENT}% of it.`,
  ],
  [
    "Overtime",
    `When time is up the gate stays open a while, and the Usurer lets his hounds loose in ${HOUND_WAVES} packs. The last pack cannot be hurt. The toll climbs again, up to ${ofPurse(LATE_TOLL_PERCENT)} HELLER with others, until the gate shuts.`,
  ],
  [
    "Pawn tickets",
    `What you carry out of a chest or off a dungeon's master is yours, as a token in your wallet. An arm is good for a set number of runs, drawn or not. On the Pawn Exchange ${EXCHANGE_FEE_PERCENT}% of every sale is burned.`,
  ],
  [
    "The errand",
    `Each run the Usurer hands you a sealed errand. Nobody else can read it until the run is over. Do it and walk out, and he pays your toll back, up to ${ofPurse(ERRAND_REFUND_PERCENT)} HELLER. Leave it and it costs nothing.`,
  ],
  [
    "Your debtor",
    `Every hero owes the Usurer. He takes ${CUT_PERCENT}% of what a run makes over its purse, toward their contract, until it is paid off and their heirloom comes back.`,
  ],
];

/** Lays the rules out, with every number, and returns what opens them. */
export function showRules(): () => void {
  const page = element("rules");
  element("rules-list").replaceChildren(
    ...RULES.map(([title, text]) => {
      const entry = document.createElement("section");
      const [head, body] = [document.createElement("h3"), document.createElement("p")];
      head.textContent = title;
      body.append(...figures(text));
      entry.append(head, body);
      return entry;
    }),
  );
  const shut = () => {
    page.hidden = true;
  };
  element("rules-shut").addEventListener("click", shut);
  takeKeys(page, (key) => {
    if (key === "Escape") shut();
  });
  return () => {
    page.hidden = false;
  };
}

/** Set once this browser has been shown how a run works. */
const HOW_KEY = "pawnished.how";

/** How a hero is moved, in the words of the screen it is played on. */
const CONTROLS = TOUCHED
  ? "The arrows walk; *Strike*, *Ability* and *Use* do the rest."
  : "*WASD* to walk, *Space* to strike, *C* for your ability, *E* to use.";

/**
 * A run in six steps, in the order it is played: a picture, a heading and
 * a line each. A word between stars stands out, one between bars is a
 * danger, and what is between tildes is the Usurer's. The figures are the
 * program's own.
 */
const STEPS: [picture: string, title: string, text: string][] = [
  [
    "logo/heller_token_64",
    `Stake ${coins(PURSE)}.`,
    `Every run puts *${coins(PURSE)}* HELLER of your purse on the line. ${CONTROLS}`,
  ],
  [
    "icons/loot_gold_dust_32",
    "Fill your purse.",
    "Kill for coins and goods. Goods are worth what the market says, and prices move as players sell.",
  ],
  [
    "site/step_borrow",
    "Borrow if you dare.",
    "The Usurer lends: bigger loans, bigger kills. Pay it back at the gate. ~Let the debt catch up and he comes to collect it himself.~",
  ],
  [
    "icons/tollkeepers_token_32",
    "The gate opens.",
    `The toll to leave *falls* the longer you wait, and never takes more than ${TOLL_CAP_PERCENT}% of what you made. When time runs out his hounds come, and the toll |climbs|.`,
  ],
  [
    "icons/coin_bag_32",
    "Walk out, or fall.",
    `Out through the gate, you keep what you carry, less the toll. Fall, and you keep at most *${KEPT_ON_DEATH_PERCENT}%* of your purse; everything you made stays below. In rooms of four and eight, *${BOUNTY_KEY}* aims ${ofPurse(BOUNTY_PERCENT)} at a rival on your screen and a second *${BOUNTY_KEY}* puts it on their head. Whoever strikes them down takes it.`,
  ],
  [
    "tickets/ticket_hound",
    "Tickets are yours.",
    "Arms and pets you carry out are pawn tickets in your wallet, *yours to keep or trade* on the Exchange. Arms wear out with use.",
  ],
];

/** How each mark is set: stars for what matters, bars for danger, tildes for the Usurer. */
const MARKS: Record<string, string> = { "*": "b", "|": "em", "~": "strong" };

/** A line with its marked words set apart. */
function marked(text: string): (string | HTMLElement)[] {
  return text.split(/(\*[^*]+\*|\|[^|]+\||~[^~]+~)/).map((part) => {
    const mark = MARKS[part[0]];
    if (!mark || part.length < 3) return part;
    const word = document.createElement(mark);
    word.textContent = part.slice(1, -1);
    return word;
  });
}

/** A rule with its figures set apart, so that the page can be scanned for one. */
function figures(text: string): (string | HTMLElement)[] {
  return text.split(/(\d+(?:\.\d+)?%?(?: seconds| HELLER)?)/).map((part, index) => {
    if (index % 2 === 0) return part;
    const figure = document.createElement("b");
    figure.textContent = part;
    return figure;
  });
}

/**
 * How a run works: on the question mark and from the bar, in the square
 * or down below, and once by itself for a browser that has not seen it.
 * `free` says whether the square is in view with nothing over it.
 */
export function showHow(free: () => boolean, numbers: () => void): void {
  const [page, done] = [element("how"), element("how-done")];
  const [short, long] = [RUN_SECONDS / 60n, LONG_RUN_SECONDS / 60n];
  element("how-lead").textContent =
    `${short} to ${long} minutes, one gate. Every choice is a trade between greed and getting out.`;
  element("how-steps").replaceChildren(
    ...STEPS.map(([picture, title, text]) => {
      const step = document.createElement("li");
      const [icon, head, body] = [
        document.createElement("img"),
        document.createElement("h3"),
        document.createElement("p"),
      ];
      [icon.src, icon.alt, head.textContent] = [`/assets/${picture}.png`, "", title];
      body.append(...marked(text));
      step.append(icon, head, body);
      return step;
    }),
  );
  const open = () => {
    page.hidden = false;
  };
  const shut = () => {
    page.hidden = true;
    localStorage.setItem(HOW_KEY, "1");
  };
  element("rules-open").addEventListener("click", () => open());
  element("how-shut").addEventListener("click", shut);
  done.addEventListener("click", shut);
  element("how-numbers").addEventListener("click", () => {
    shut();
    numbers();
  });
  takeKeys(page, (key) => {
    if (key === "Escape" || key === "Enter" || key === "?") shut();
  });
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (!repeat && key === "?") open();
  });
  // Once, to whoever stands on the square for the first time.
  if (localStorage.getItem(HOW_KEY) !== null) return;
  const waiting = setInterval(() => {
    if (!free()) return;
    clearInterval(waiting);
    if (localStorage.getItem(HOW_KEY) === null) open();
  }, 300);
}
