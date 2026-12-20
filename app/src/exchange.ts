import { proceeds, type Lot } from "./chain/exchange";
import { GEAR, wear, type Ticket } from "./chain/gear";
import { coins } from "./chain/heller";
import type { Session } from "./chain/session";
import { EXCHANGE_FEE_PERCENT, H_E_L_L_E_R, SCRAP_PRICE, type Gear } from "./generated";
import { element, takeKeys } from "./hud";

const KINDS = Object.keys(GEAR).map(Number) as Ticket["gear"][];

function tag<K extends keyof HTMLElementTagNameMap>(name: K, text = "", className = "") {
  const made = document.createElement(name);
  [made.textContent, made.className] = [text, className];
  return made;
}

/**
 * A card on a tab: the ticket on it, on its plate a price or a word, under
 * it the ticket's name and a line, and then what there is to do. A card can
 * stand for several tickets of a kind, and an arm's says what is left in it.
 */
function card(
  gear: Ticket["gear"],
  line: string,
  { held = true, count = 1, left }: { held?: boolean; count?: number; left?: number },
  plate: HTMLElement,
  ...deal: (HTMLElement | undefined)[]
) {
  const made = tag("li", "", held ? "lot" : "lot empty");
  if (held) made.dataset.rarity = GEAR[gear].rarity;
  made.classList.toggle("spent", left === 0);
  const image = tag("img");
  [image.src, image.alt] = [`/assets/tickets/${GEAR[gear].file}.png`, ""];
  plate.classList.add("plate");
  made.append(image, plate, tag("b", GEAR[gear].name));
  if (count > 1) made.append(tag("i", `×${count}`, "count"));
  if (line) made.append(tag("span", line));
  const worn = wear(gear, left);
  if (worn) {
    const pips = tag("span", worn.says, "wear");
    // The pips are drawn for an arm that lasts three runs.
    if (worn.whole === 3) pips.dataset.runs = String(worn.runs);
    made.append(pips);
  }
  made.append(...deal.filter((part) => part !== undefined));
  return made;
}

function button(label: string, act?: () => void): HTMLButtonElement {
  const made = tag("button", label);
  made.disabled = !act;
  if (act) made.addEventListener("click", act);
  return made;
}

const heller = (units: bigint) => `${coins(units)} HELLER`;

/** A price in HELLER as typed, in units. Nothing if it is no price. */
function typed(text: string): bigint | undefined {
  const price = Number(text);
  return Number.isFinite(price) && price > 0
    ? BigInt(Math.round(price * Number(H_E_L_L_E_R)))
    : undefined;
}

function ago(seconds: bigint): string {
  const minutes = Math.max(0, Math.floor(Date.now() / 60_000 - Number(seconds) / 60));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h ago` : `${Math.floor(hours / 24)} d ago`;
}

/**
 * The Pawn Exchange, opened from the square on X or its button. Buy shows
 * each kind of ticket at its cheapest price, and every offer of a kind
 * that is looked into. Sell shows the wallet's own tickets.
 * Every price is in HELLER and is what the buyer pays: the fee comes out of
 * it.
 */
export function showExchange(session: Session): void {
  const [page, open, lots, note] = [
    element("exchange"),
    element("exchange-open"),
    element("exchange-lots"),
    element("exchange-note"),
  ];
  const tabs = { buy: element("exchange-buy"), sell: element("exchange-sell") };
  let tab: keyof typeof tabs = "buy";
  /** The kind whose every offer is laid out on the Buy tab, if one was looked into. */
  let opened: Ticket["gear"] | undefined;

  /** Does one thing on the Exchange and shows what came of it. */
  const deal = async (doing: Promise<void>) => {
    session.note = "";
    fill();
    await doing;
    note.textContent = session.note;
    session.note = "";
    fill();
  };

  /** What others offer of a kind: what can be bought now first, and of that the cheapest. */
  const offered = (gear: Gear): Lot[] =>
    session.lots
      .filter((lot) => lot.gear === gear && !session.isMine(lot))
      .sort((a, b) => Number(a.inRun) - Number(b.inRun) || Number(a.price - b.price));

  /** One lot to buy, with its price against what its kind last sold for. */
  const offer = (lot: Lot, line: string, more?: HTMLElement) => {
    const last = session.trade.lastPrice[lot.gear] ?? 0n;
    const price = tag("strong", coins(lot.price));
    if (last && lot.price !== last) {
      const dearer = lot.price > last;
      price.append(tag("i", dearer ? " ▲" : " ▼", dearer ? "up" : "down"));
    }
    const short = (session.pocket ?? 0n) < lot.price;
    const able = !lot.inRun && !short && !session.trading;
    const buy = button("Buy", able ? () => void deal(session.buyTicket(lot)) : undefined);
    const why = lot.inRun ? "Worn in a run just now" : short ? "More than you have" : "";
    return card(lot.gear, line, { left: lot.left }, price, buy, tag("small", why), more);
  };

  /** A row of cards under the name of what they have in common. */
  const lot = (name: string, cards: HTMLElement[]) =>
    cards.length > 0 ? [tag("li", name, "heading"), ...cards] : [];

  const buying = () => {
    const lots = opened === undefined ? [] : offered(opened);
    // A kind that was looked into and has sold out is shut again.
    if (lots.length === 0) opened = undefined;
    if (opened !== undefined) {
      const back = tag("li", "", "back");
      const shut = button("← All tickets", () => {
        opened = undefined;
        fill();
      });
      back.append(shut, tag("b", `${GEAR[opened].name} · ${lots.length} on offer`));
      return [back, ...lots.map((lot) => offer(lot, `Offered by ${session.names.of(lot.seller)}`))];
    }
    // What can be bought comes first. The rest is shown for what there is to find.
    const [up, rest]: HTMLElement[][] = [[], []];
    for (const gear of KINDS) {
      const [cheapest, ...others] = offered(gear);
      if (!cheapest) {
        const last = session.trade.lastPrice[gear] ?? 0n;
        const sold = last ? `Last sold for ${heller(last)}.` : "None sold yet.";
        rest.push(card(gear, sold, { held: false }, tag("small", "None on offer")));
        continue;
      }
      const all = button(`All ${others.length + 1} on offer`, () => {
        opened = gear;
        fill();
      });
      all.className = "more";
      up.push(offer(cheapest, GEAR[gear].does, others.length > 0 ? all : undefined));
    }
    const nothing = "Nothing on offer right now. Carry something out and list it.";
    return [
      ...(up.length > 0 ? lot("On offer", up) : [tag("li", nothing, "word")]),
      ...lot("What can be found", rest),
    ];
  };

  /** A ticket of the wallet's to put a price on. `count` of them are alike, and one is listed. */
  const unlisted = (ticket: Ticket, count: number) => {
    const last = session.trade.lastPrice[ticket.gear] ?? 0n;
    const price = tag("input");
    Object.assign(price, { type: "number", min: "0", step: "any", placeholder: "Price" });
    price.setAttribute("aria-label", `Price for ${GEAR[ticket.gear].name} in HELLER`);
    if (last) price.value = coins(last);
    const [sell, get] = [button(count > 1 ? "List one" : "List"), tag("small")];
    const reckon = () => {
      const sum = typed(price.value);
      get.textContent = sum ? `You receive ${heller(proceeds(sum))}` : "Name your price";
      sell.disabled = !sum || session.trading;
    };
    price.addEventListener("input", reckon);
    price.addEventListener("keydown", ({ key }) => key === "Enter" && sell.click());
    sell.addEventListener("click", () => {
      const sum = typed(price.value);
      if (sum) void deal(session.listTicket(ticket, sum));
    });
    reckon();
    const sold = last ? `Last sold for ${heller(last)}.` : "None sold yet.";
    return card(ticket.gear, sold, { count, left: ticket.charges?.left }, price, sell, get);
  };

  /** The wallet's own lot, to take down again. */
  const listed = (ticket: Ticket, lot: Lot) => {
    const down = button(
      "Take down",
      session.trading ? undefined : () => void deal(session.takeDown(lot)),
    );
    const left = ticket.charges?.left;
    return card(ticket.gear, "On offer.", { left }, tag("strong", coins(lot.price)), down);
  };

  /** An arm with nothing left in it: the Merchant takes it for its iron, or it is kept. */
  const spent = (ticket: Ticket) => {
    const scrap = button(
      "Scrap it",
      session.trading ? undefined : () => void deal(session.scrapTicket(ticket)),
    );
    const pays = `The Merchant pays ${heller(SCRAP_PRICE)} for the iron.`;
    const keep = tag("small", "Or keep it: a keepsake in your Pawn Book.");
    return card(ticket.gear, pays, { left: 0 }, tag("strong", coins(SCRAP_PRICE)), scrap, keep);
  };

  /**
   * The wallet's tickets in three lots: what is on offer, what can be put on
   * offer, and the arms with nothing left in them. Those that are alike share
   * a card; every arm has its own.
   */
  const selling = () => {
    const [up, free, used]: HTMLElement[][] = [[], [], []];
    for (const gear of KINDS) {
      const mine = session.tickets.filter((ticket) => ticket.gear === gear);
      const rest = mine.filter((ticket) => {
        const lot = session.lotOf(ticket);
        if (lot) up.push(listed(ticket, lot));
        return !lot;
      });
      if (rest.length === 0) continue;
      if (!GEAR[gear].arm) free.push(unlisted(rest[0], rest.length));
      else
        for (const arm of rest) {
          if (arm.charges?.left === 0) used.push(spent(arm));
          else free.push(unlisted(arm, 1));
        }
    }
    return [...lot("On offer", up), ...lot("To sell", free), ...lot("Spent", used)];
  };

  function fill(): void {
    for (const [name, at] of Object.entries(tabs)) {
      at.setAttribute("aria-selected", String(name === tab));
    }
    element("exchange-purse").textContent = `You have ${heller(session.pocket ?? 0n)}.`;
    const cards = tab === "buy" ? buying() : selling();
    lots.replaceChildren(...cards);
    element("exchange-none").hidden = cards.length > 0;
    const sales = session.trade.sales.map(({ gear, price, at }) => {
      const line = tag("li");
      line.append(
        tag("b", GEAR[gear as Ticket["gear"]].name),
        // The coin before it says what it is counted in.
        tag("span", coins(price)),
        tag("small", ago(at)),
      );
      return line;
    });
    element("exchange-sales").replaceChildren(...sales);
    element("exchange-quiet").hidden = sales.length > 0;
  }

  const show = () => {
    // Only for who is free on the square: nothing is traded from a seat or from down below.
    if (!session.canChoose()) return;
    note.textContent = "";
    fill();
    page.hidden = false;
    // A fresh look, unless a price is being typed by the time it is back.
    void session.browse().then(
      () => lots.contains(document.activeElement) || fill(),
      () => {},
    );
  };
  const shut = () => {
    page.hidden = true;
  };
  for (const name of ["buy", "sell"] as const) {
    tabs[name].addEventListener("click", () => {
      tab = name;
      fill();
    });
  }
  element("exchange-fee").textContent =
    `${EXCHANGE_FEE_PERCENT}% of it is the exchange fee, which is burned. The seller receives the rest.`;
  open.addEventListener("click", show);
  element("exchange-shut").addEventListener("click", shut);
  takeKeys(page, (key) => {
    if (key === "Escape") shut();
  });
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (!repeat && key.toLowerCase() === "x") show();
  });
}
