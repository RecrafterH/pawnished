import { proceeds, type Lot } from "./chain/exchange";
import { GEAR, type Ticket } from "./chain/gear";
import { coins } from "./chain/heller";
import type { Session } from "./chain/session";
import { EXCHANGE_FEE_PERCENT, H_E_L_L_E_R, type Gear } from "./generated";
import { element, takeKeys } from "./hud";

const KINDS = Object.keys(GEAR).map(Number) as Ticket["gear"][];

function tag<K extends keyof HTMLElementTagNameMap>(name: K, text = "", className = "") {
  const made = document.createElement(name);
  [made.textContent, made.className] = [text, className];
  return made;
}

/** One ticket on a tab: its picture, its name and a line, and on the right what there is to do. */
function row(gear: Ticket["gear"], line: string, held: boolean, ...deal: HTMLElement[]) {
  const made = tag("li", "", held ? "lot" : "lot empty");
  if (held) made.dataset.rarity = GEAR[gear].rarity;
  const image = tag("img");
  [image.src, image.alt] = [`/assets/tickets/${GEAR[gear].file}.png`, ""];
  const [about, right] = [tag("div"), tag("div", "", "deal")];
  about.append(tag("b", GEAR[gear].name), tag("span", line));
  right.append(...deal);
  made.append(image, about, right);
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
 * each kind of ticket at its cheapest price, Sell the wallet's own tickets.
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

  /** Does one thing on the Exchange and shows what came of it. */
  const deal = async (doing: Promise<void>) => {
    session.note = "";
    fill();
    await doing;
    note.textContent = session.note;
    session.note = "";
    fill();
  };

  /** The cheapest of a kind that someone else offers: one that can be bought now, if any. */
  const cheapest = (gear: Gear): Lot | undefined => {
    const others = session.lots
      .filter((lot) => lot.gear === gear && !session.isMine(lot))
      .sort((a, b) => Number(a.inRun) - Number(b.inRun) || Number(a.price - b.price));
    return others[0];
  };

  const buying = () =>
    KINDS.map((gear) => {
      const lot = cheapest(gear);
      const last = session.trade.lastPrice[gear] ?? 0n;
      const sold = last ? `Last sold for ${heller(last)}.` : "None sold yet.";
      if (!lot) return row(gear, sold, false, tag("small", "None on offer"));
      const price = tag("strong", heller(lot.price));
      if (last && lot.price !== last) {
        const dearer = lot.price > last;
        price.append(tag("i", dearer ? " ▲" : " ▼", dearer ? "up" : "down"));
      }
      const short = (session.pocket ?? 0n) < lot.price;
      const able = !lot.inRun && !short && !session.trading;
      const buy = button("Buy", able ? () => void deal(session.buyTicket(lot)) : undefined);
      const why = lot.inRun ? "Worn in a run just now" : short ? "More than you have" : "";
      return row(gear, GEAR[gear].does, true, price, buy, tag("small", why));
    });

  const selling = () =>
    session.tickets.map((ticket) => {
      const lot = session.lotOf(ticket);
      if (lot) {
        const down = button(
          "Take down",
          session.trading ? undefined : () => void deal(session.takeDown(lot)),
        );
        return row(ticket.gear, "On offer.", true, tag("strong", heller(lot.price)), down);
      }
      const last = session.trade.lastPrice[ticket.gear] ?? 0n;
      const price = tag("input");
      Object.assign(price, { type: "number", min: "0", step: "any", placeholder: "0" });
      price.setAttribute("aria-label", `Price for ${GEAR[ticket.gear].name} in HELLER`);
      if (last) price.value = coins(last);
      const asked = tag("label");
      asked.append(price, " HELLER");
      const [sell, get] = [button("List"), tag("small")];
      const reckon = () => {
        const sum = typed(price.value);
        get.textContent = sum ? `You receive ${heller(proceeds(sum))}` : "Name your price";
        sell.disabled = !sum || session.trading;
      };
      price.addEventListener("input", reckon);
      sell.addEventListener("click", () => {
        const sum = typed(price.value);
        if (sum) void deal(session.listTicket(ticket, sum));
      });
      reckon();
      const sold = last ? `Last sold for ${heller(last)}.` : "None sold yet.";
      return row(ticket.gear, sold, true, asked, sell, get);
    });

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
        tag("span", heller(price)),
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
