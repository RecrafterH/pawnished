import { proceeds, type Lot } from "./chain/exchange";
import { GEAR, wear, type Ticket } from "./chain/gear";
import { coins } from "./chain/heller";
import { explorer } from "./chain/endpoints";
import type { Session } from "./chain/session";
import { EXCHANGE_FEE_PERCENT, H_E_L_L_E_R, SCRAP_PRICE, type Gear } from "./generated";
import { element, tag, takeKeys } from "./hud";

const KINDS = Object.keys(GEAR).map(Number) as Ticket["gear"][];

/**
 * A card on a tab: the ticket with what is left in it on the picture,
 * under it the ticket's name and a line, then its price beside what there
 * is to do, and under that whatever else there is to say. A card can stand
 * for several tickets of a kind.
 */
function card(
  gear: Ticket["gear"],
  line: string,
  { count = 1, left, mine = false }: { count?: number; left?: number; mine?: boolean },
  price: HTMLElement,
  act: HTMLElement,
  ...under: (HTMLElement | undefined)[]
) {
  const made = tag("li", "", "lot");
  made.dataset.rarity = GEAR[gear].rarity;
  made.classList.toggle("spent", left === 0);
  const shot = picture(gear);
  const worn = pips(gear, left);
  if (worn) shot.append(worn);
  // What the ticket does, in a panel of the game's own, for whoever points at its picture.
  const tip = tag("div", "", "tip");
  const { does, from } = GEAR[gear];
  tip.append(
    tag("b", named(gear)),
    ...sentences(does).map((line) => tag("p", line)),
    tag("p", from),
  );
  if (count > 1) shot.append(tag("i", `×${count}`, "count"));
  if (mine) made.append(tag("i", "Yours", "ribbon"));
  const row = tag("div", "", "row");
  price.classList.add("price");
  row.append(price, act);
  made.append(shot, tip, tag("b", named(gear)), tag("span", line), row);
  made.append(...under.filter((part) => part !== undefined));
  return made;
}

/** A ticket's picture in its frame. */
function picture(gear: Ticket["gear"]) {
  const [shot, image] = [tag("div", "", "shot"), tag("img")];
  [image.src, image.alt] = [`/assets/tickets/${GEAR[gear].file}.png`, ""];
  shot.append(image);
  return shot;
}

const sentences = (text: string) => text.split(/(?<=\.) /);

/** An arm that holds no more than this shows a pip a use, and one that holds more a pip a run. */
const PIPS = 6;

/** What is left in an arm, as pips. Nothing for what is no arm. */
function pips(gear: Ticket["gear"], uses?: number) {
  const worn = wear(gear, uses);
  if (!worn) return undefined;
  const { holds } = GEAR[gear].arm!;
  const [lit, of] = holds <= PIPS ? [uses!, holds] : [worn.runs, worn.whole];
  const made = tag("span", "", "wear");
  made.title = worn.says;
  for (let pip = 0; pip < of; pip++) made.append(tag("i", "", pip < lit ? "" : "out"));
  return made;
}

/** Where a ticket or a wallet can be looked up. */
function view(address: string, as: string): HTMLAnchorElement {
  const link = tag("a", as);
  Object.assign(link, { href: explorer(address), target: "_blank", rel: "noopener" });
  return link;
}

/** A ticket's name as a board has it: without its article. */
const named = (gear: Ticket["gear"]) => GEAR[gear].name.replace(/^The /, "");

function button(label: string, act?: () => void): HTMLButtonElement {
  const made = tag("button", label);
  made.disabled = !act;
  if (act) made.addEventListener("click", act);
  return made;
}

/** A tenth of a HELLER: prices are named no finer. */
const TENTH = H_E_L_L_E_R / 10n;
/** A price that its kind last sold for more than this many times over is asked about first. */
const CHEAP = 2n;

/** A price in HELLER as typed, in units. Nothing if it is no price. */
function typed(text: string): bigint | undefined {
  const tenths = Math.round(Number(text) * 10);
  return Number.isFinite(tenths) && tenths > 0 ? BigInt(tenths) * TENTH : undefined;
}

const WEEK_SECONDS = 7 * 24 * 60 * 60;
/** An offer at this many times what its kind last sold for is told so. */
const STEEP = 2n;

function ago(seconds: bigint): string {
  const minutes = Math.max(0, Math.floor(Date.now() / 60_000 - Number(seconds) / 60));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h ago` : `${Math.floor(hours / 24)} d ago`;
}

/** How often the open Exchange is looked at afresh. */
const FRESH_MS = 10_000;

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
  let spentShown = false;
  /** What the page shows, in one line: a fresh look draws it again only when that changed. */
  const shown = () =>
    JSON.stringify(
      [session.lots, session.trade, session.pocket, session.tickets],
      (_, value: unknown) => (typeof value === "bigint" ? String(value) : value),
    );
  let drawn = "";

  /** Does one thing on the Exchange and shows what came of it. */
  const deal = async (doing: Promise<void>) => {
    session.note = "";
    fill();
    await doing;
    note.textContent = session.note;
    note.classList.remove("done");
    session.note = "";
    fill();
  };

  /** Buys a lot, and says where the ticket went once it is no longer on offer. */
  const buy = async (lot: Lot) => {
    await deal(session.buyTicket(lot));
    const gone = !session.lots.some(({ listing }) => listing === lot.listing);
    if (gone && !note.textContent) {
      note.textContent = `Bought. ${named(lot.gear)} is in your Pawn Book.`;
      note.classList.add("done");
    }
  };

  /** Every offer of a kind: what can be bought now first, and of that the cheapest. */
  const offered = (gear: Gear): Lot[] =>
    session.lots
      .filter((lot) => lot.gear === gear)
      .sort((a, b) => Number(a.inRun) - Number(b.inRun) || Number(a.price - b.price));

  /** What there is to press on a lot, and why not if there is nothing. */
  const buying = (lot: Lot, mine: string): [HTMLElement, string] => {
    // The player's own offer has nothing to press: it is taken down under Sell.
    if (session.isMine(lot)) return [tag("em", mine), ""];
    const short = (session.pocket ?? 0n) < lot.price;
    const able = !lot.inRun && !short && !session.trading;
    const why = lot.inRun ? "Worn in a run just now" : short ? "More than you have" : "";
    return [button("Buy", able ? () => void buy(lot) : undefined), why];
  };

  /** One lot to buy, as a card. */
  const offer = (lot: Lot, line: string, ...under: (HTMLElement | undefined)[]) => {
    const [act, why] = buying(lot, "Yours");
    const about = { left: lot.left, mine: session.isMine(lot) };
    const price = tag("strong", coins(lot.price));
    return card(lot.gear, line, about, price, act, tag("small", why), ...under);
  };

  /** A row of cards under the name of what they have in common. */
  const lot = (name: string, cards: HTMLElement[]) =>
    cards.length > 0 ? [tag("li", name, "heading"), ...cards] : [];

  /** What a kind went for in the sales the Exchange remembers, the oldest first. */
  const history = (gear: Gear) =>
    session.trade.sales.filter((sale) => sale.gear === gear).sort((a, b) => Number(a.at - b.at));

  /**
   * A kind looked into, as a page of its own: the ticket large, what it
   * does, what it last went for, and every offer of it in a row, the
   * cheapest first.
   */
  const kind = (gear: Ticket["gear"], lots: Lot[]) => {
    const page = tag("li", "", "ticket");
    page.dataset.rarity = GEAR[gear].rarity;
    const back = button("< All tickets", () => {
      opened = undefined;
      fill();
    });
    back.className = "more";
    const { arm, rarity, does, from } = GEAR[gear];
    const lasts = arm ? `an arm · ${arm.holds} ${arm.use}s` : "never wears out";
    const about = tag("div", "", "about");
    const name = tag("h3", named(gear));
    // A ticket is a token of its own on Solana. The cheapest on offer is the one to look up.
    name.append(view(lots[0].mint, "on Solana ↗"));
    about.append(name, tag("p", `${rarity} · ${lasts}`, "dim"), tag("p", `${does} ${from}`));
    const last = session.trade.lastPrice[gear] ?? 0n;
    const sales = history(gear);
    if (last && sales.length > 0) {
      const now = Date.now() / 1000;
      const week = sales.filter(({ at }) => now - Number(at) < WEEK_SECONDS).length;
      const sold = tag("p", "Last sold ", "sold");
      const more = week > 1 ? ` · ${week} sold this week` : "";
      sold.append(tag("span", coins(last)), ` · ${ago(sales[sales.length - 1].at)}${more}`);
      about.append(sold);
    }
    const rows = tag("ul");
    rows.append(
      ...lots.map((lot) => {
        const row = tag("li");
        const [act, why] = buying(lot, "Yours");
        row.title = why;
        const cost = tag("span", "", "cost");
        cost.append(tag("strong", coins(lot.price), "price"));
        // A price far over the last sale is said in words, to spare a buyer the mistake.
        if (last && lot.price >= STEEP * last) {
          cost.append(tag("em", `${lot.price / last}× the last sale`, "steep"));
        }
        row.append(
          tag("b", session.names.of(lot.seller)),
          pips(gear, lot.left) ?? tag("span"),
          cost,
          act,
        );
        return row;
      }),
    );
    about.append(
      tag("h4", "On offer · cheapest first"),
      rows,
      tag(
        "small",
        `${arm ? "A bought arm comes with the wear it has. " : ""}Every sale is on Solana.`,
      ),
    );
    const shot = picture(gear);
    page.append(back, shot, about);
    return [page];
  };

  const overview = () => {
    const lots = opened === undefined ? [] : offered(opened);
    // A kind that was looked into and has sold out is shut again.
    if (lots.length === 0) opened = undefined;
    if (opened !== undefined) return kind(opened, lots);
    // What is on offer comes first, the cheapest kind first. The rest is shown small.
    const up: { low: bigint; card: HTMLElement }[] = [];
    const rest = tag("li", "", "found");
    for (const gear of KINDS) {
      const all = offered(gear);
      if (all.length === 0) {
        const tile = tag("span", named(gear));
        const image = tag("img");
        [image.src, image.alt] = [`/assets/tickets/${GEAR[gear].file}.png`, ""];
        tile.prepend(image);
        tile.title = `${GEAR[gear].does} ${GEAR[gear].from}`;
        rest.append(tile);
        continue;
      }
      // One card a kind: it sells the cheapest that is not the player's own.
      const cheapest = all.find((lot) => !session.isMine(lot)) ?? all[0];
      // Several of a kind are counted on the card, and it opens all of them.
      const several = all.length > 1 ? tag("small", `${all.length} on offer`) : undefined;
      const card = offer(cheapest, GEAR[gear].brief, several);
      // The whole card opens its kind. Its button still buys.
      card.classList.add("opens");
      card.tabIndex = 0;
      const open = () => {
        opened = gear;
        fill();
      };
      card.addEventListener("click", ({ target }) => {
        if (!(target instanceof HTMLButtonElement)) open();
      });
      card.addEventListener("keydown", ({ key, target }) => {
        if (key === "Enter" && target === card) open();
      });
      up.push({ low: cheapest.price, card });
    }
    const cards = up.sort((a, b) => Number(a.low - b.low)).map(({ card }) => card);
    // With nothing on offer but the player's own, the room beside it says what to do next.
    if (session.lots.length > 0 && session.lots.every((lot) => session.isMine(lot))) {
      const hint = tag("li", "Only yours so far. Found something down there? ", "hint");
      hint.append(button("Pawn it under Sell.", () => element("exchange-sell").click()));
      cards.push(hint);
    }
    const nothing = "Nothing on offer yet. Pawn the first under Sell.";
    return [
      ...(cards.length > 0
        ? lot("On offer · cheapest first", cards)
        : [tag("li", nothing, "word")]),
      ...(rest.childElementCount > 0
        ? [tag("li", "Can be found · not on offer yet", "heading dim"), rest]
        : []),
    ];
  };

  /**
   * A ticket of the wallet's to put a price on. `count` of them are alike,
   * and one is pawned. The price is typed or stepped, by one or with Shift
   * by five, and what it pays is said as it is named.
   */
  const unlisted = (ticket: Ticket, count: number) => {
    const last = session.trade.lastPrice[ticket.gear] ?? 0n;
    const price = tag("input");
    // Empty until the seller names a price: what its kind last went for is
    // offered on the chip beside it, never put in as if it were one.
    Object.assign(price, { inputMode: "decimal", maxLength: 7, placeholder: "price" });
    price.setAttribute("aria-label", `Price for ${GEAR[ticket.gear].name} in HELLER`);
    const [sell, get, against] = [
      button(count > 1 ? "Pawn one" : "Pawn it"),
      tag("small"),
      tag("small"),
    ];
    /** The low price the seller has been asked about, to be pressed once more. */
    let asked = 0n;
    const put = (value: string) => {
      price.value = value;
      reckon();
    };
    const chip = last
      ? button(`last sold ${coins(last)}`, () => put(coins((last / TENTH) * TENTH)))
      : undefined;
    if (chip) chip.className = "chip";
    const reckon = () => {
      const sum = typed(price.value);
      const kept = sum ? proceeds(sum) : 0n;
      get.textContent = sum ? `You get ${coins(kept)} · ${coins(sum - kept)} burned` : "";
      const over = sum && last ? Math.round((Number(sum - last) * 100) / Number(last)) : 0;
      against.textContent =
        !sum || !last
          ? ""
          : over === 0
            ? "What the last one sold for"
            : `${Math.abs(over)}% ${over > 0 ? "over" : "under"} the last sale`;
      // A price far under the last sale is asked about once before it is taken.
      const sure = !!sum && sum === asked;
      against.classList.toggle("warning", sure);
      if (sure) against.textContent += ". Press again to pawn it.";
      sell.textContent = sure ? "Sure?" : count > 1 ? "Pawn one" : "Pawn it";
      if (!sure) asked = 0n;
      if (chip) chip.hidden = !!sum;
      sell.disabled = !sum || session.trading;
    };
    const step = (by: number) => {
      const next = Math.max(0, Math.round(((Number(price.value) || 0) + by) * 10) / 10);
      put(next ? String(next) : "");
    };
    const stepper = (label: string, by: number) => {
      const made = tag("button", label, "step");
      made.setAttribute("aria-label", by < 0 ? "A lower price" : "A higher price");
      made.addEventListener("click", ({ shiftKey }) => step(shiftKey ? 5 * by : by));
      return made;
    };
    // Digits and one place after the point, whatever is typed or pasted.
    price.addEventListener("input", () => {
      const clean = price.value
        .replace(",", ".")
        .replace(/[^\d.]/g, "")
        .replace(/^(\d*\.?\d?).*$/, "$1");
      if (clean !== price.value) price.value = clean;
      reckon();
    });
    price.addEventListener("keydown", (event) => {
      const { key, shiftKey } = event;
      if (key === "Enter") sell.click();
      if (key !== "ArrowUp" && key !== "ArrowDown") return;
      event.preventDefault();
      step((key === "ArrowUp" ? 1 : -1) * (shiftKey ? 5 : 1));
    });
    sell.addEventListener("click", () => {
      const sum = typed(price.value);
      if (!sum) return;
      if (last && sum * CHEAP < last && sum !== asked) {
        asked = sum;
        return reckon();
      }
      void deal(session.listTicket(ticket, sum));
    });
    reckon();
    const entry = tag("div", "", "entry");
    const field = tag("label");
    field.append(price);
    entry.append(stepper("−", -1), field, stepper("+", 1));
    const about = { count, left: ticket.charges?.left };
    return card(ticket.gear, GEAR[ticket.gear].brief, about, entry, sell, chip, get, against);
  };

  /** The wallet's own lot, to take down again. */
  const listed = (ticket: Ticket, lot: Lot) => {
    const down = button(
      "Take down",
      session.trading ? undefined : () => void deal(session.takeDown(lot)),
    );
    down.className = "quiet";
    const left = ticket.charges?.left;
    const price = tag("strong", coins(lot.price));
    return card(ticket.gear, GEAR[ticket.gear].brief, { left, mine: true }, price, down);
  };

  /** An arm with nothing left in it: the Merchant takes it for its iron, or it is kept. */
  const spent = (ticket: Ticket) => {
    const scrap = button(
      "Scrap it",
      session.trading ? undefined : () => void deal(session.scrapTicket(ticket)),
    );
    const keep = tag("small", "Or keep it: a keepsake in your Pawn Book.");
    const pays = tag("strong", coins(SCRAP_PRICE));
    return card(ticket.gear, "The Merchant pays for the iron.", { left: 0 }, pays, scrap, keep);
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
    // What is spent is of no use to a buyer, so it is folded away until asked for.
    const fold = tag("li", "", "fold");
    const none = `${used.length} with nothing left in ${used.length > 1 ? "them" : "it"}`;
    fold.append(
      button(`${spentShown ? "▾" : "▸"} Spent · ${none} (kept in your Pawn Book)`, () => {
        spentShown = !spentShown;
        fill();
      }),
    );
    const spentLot = used.length === 0 ? [] : [fold, ...(spentShown ? used : [])];
    // What is on offer and what can be put on offer stand side by side, so that the tab fits one screen.
    const sides = tag("li", "", "sides");
    for (const [name, cards] of [
      ["On offer", up],
      ["To sell · name a price, then pawn it", free],
    ] as const) {
      if (cards.length === 0) continue;
      const [side, row] = [tag("div"), tag("ul")];
      side.style.flexGrow = String(cards.length);
      row.append(...cards);
      side.append(tag("p", name, "heading"), row);
      sides.append(side);
    }
    return [...(sides.childElementCount > 0 ? [sides] : []), ...spentLot];
  };

  function fill(): void {
    for (const [name, at] of Object.entries(tabs)) {
      at.setAttribute("aria-selected", String(name === tab));
    }
    element("exchange-purse").replaceChildren(
      // To one place and rounded down: never more than there is.
      tag("b", coins(((session.pocket ?? 0n) / TENTH) * TENTH)),
      " HELLER yours",
    );
    const cards = tab === "buy" ? overview() : selling();
    lots.replaceChildren(...cards);
    element("exchange-none").hidden = cards.length > 0;
    const sales = session.trade.sales.map(({ gear, price, at, buyer }) => {
      const [line, under] = [tag("li"), tag("p")];
      // A sale records who bought and not which ticket, so that is what can be looked up.
      const who = view(buyer, "buyer");
      // The coin before the sum says what it is counted in.
      under.append(tag("span", coins(price)), ` · ${ago(at)} · `, who);
      line.append(tag("b", named(gear as Ticket["gear"])), under);
      return line;
    });
    element("exchange-sales").replaceChildren(...sales);
    element("exchange-quiet").hidden = sales.length > 0;
    drawn = shown();
  }

  /**
   * A fresh look while the page is open, as others buy and offer meanwhile.
   * The next is only asked for once this one is back, however long it took.
   * The page is drawn again only if something changed, and not while a
   * price is being named.
   */
  let looking: ReturnType<typeof setTimeout> | undefined;
  const look = () =>
    void session
      .browse()
      .then(
        () => {
          const naming = [...lots.querySelectorAll("input")].some((price) => price.value);
          if (!page.hidden && !naming && shown() !== drawn) fill();
        },
        () => {},
      )
      .finally(() => {
        if (!page.hidden) looking = setTimeout(look, FRESH_MS);
      });
  const show = () => {
    // Only for who is free on the square: nothing is traded from a seat or from down below.
    if (!session.canChoose()) return;
    note.textContent = "";
    fill();
    const opening = page.hidden;
    page.hidden = false;
    if (opening) {
      clearTimeout(looking);
      look();
    }
  };
  const shut = () => {
    page.hidden = true;
    clearTimeout(looking);
  };
  for (const name of ["buy", "sell"] as const) {
    tabs[name].addEventListener("click", () => {
      tab = name;
      fill();
    });
  }
  element("exchange-fee").textContent = `${EXCHANGE_FEE_PERCENT}% of each sale is burned.`;
  open.addEventListener("click", show);
  element("exchange-shut").addEventListener("click", shut);
  takeKeys(page, (key) => {
    if (key === "Escape") shut();
  });
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (!repeat && key.toLowerCase() === "x") show();
  });
}
