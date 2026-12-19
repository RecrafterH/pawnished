import { owing } from "./chain/contracts";
import { explorer } from "./chain/endpoints";
import { GEAR, type Slot } from "./chain/gear";
import { coins } from "./chain/heller";
import { DUNGEONS, seatsOf } from "./chain/lobbies";
import { PURSE, type Offer, type Session } from "./chain/session";
import { SEAT_COLOURS } from "./game/seats";
import type { Town } from "./game/town";
import { DEBTORS } from "./heroes";
import { card, post, tell, type Receipt, type Story } from "./story";
import { WARES } from "./wares";
import { canSignIn, sendCode, signedInAs, signIn, signOut } from "./signin";
import { connect, disconnect, wallets } from "./wallet";
import {
  H_E_L_L_E_R as HELLER,
  LIQUIDATION_PERCENT,
  Dungeon,
  H_E_A_R_T as HEART,
  Gear,
  Hero,
  LOBBY_SECONDS,
  Potion,
  RoomSize,
  MASTER_WARNING_TICKS,
  SLOTS_PER_SECOND,
  TICK_SLOTS,
} from "./generated";

/** Set once the player has walked out of a run. Brewing is kept from them until then. */
const ESCAPED_KEY = "pawnished.escaped";

/** How long news of the dungeon stays on screen, in seconds. */
const NEWS_SECONDS = 8;

/** A dungeon's master is heard this long before he wakes. */
const MASTER_WARNING_SECONDS = Number(
  (BigInt(MASTER_WARNING_TICKS) * TICK_SLOTS) / SLOTS_PER_SECOND,
);
/** What the news says of each dungeon's master before he wakes and once he has. */
const MASTER_NEWS: Record<Dungeon, { stirs: string; awake: string }> = {
  [Dungeon.OldMint]: {
    stirs: "The coin press groans. Something big is waking.",
    awake: "Every blow knocks gold off him.",
  },
  [Dungeon.Blackwood]: {
    stirs: "The wood goes quiet. Something big is waking.",
    awake: "Every blow knocks gold off him, and he calls his pack.",
  },
  [Dungeon.Hoard]: {
    stirs: "The gold shifts. Something big is waking.",
    awake: "Every blow knocks gold off him. Keep out of his fire.",
  },
};

/** What the Usurer's stall offers to pay off at once, in HELLER. Its last button pays it all. */
const REPAYMENTS = [5n, 25n, undefined];

/** The debtor picked last, by their number in the program's `Hero`. */
const HERO_KEY = "pawnished.hero";
const DUNGEON_KEY = "pawnished.dungeon";

/** The ways down, as the buttons name them. Each has its number key at the gate. */
const ROOMS: [RoomSize, string][] = [
  [RoomSize.Solo, "Alone"],
  [RoomSize.Duel, "Duel"],
  [RoomSize.Squad, "Squad of 4"],
  [RoomSize.Full, "Room of 8"],
];

export const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/**
 * Gives a page the keys for as long as it is up: the game under it hears
 * none of them. A key let go still reaches the game, or one held down when
 * the page came up would stay down.
 */
export function takeKeys(page: HTMLElement, onKey: (key: string) => void): void {
  window.addEventListener(
    "keydown",
    (event) => {
      if (page.hidden) return;
      event.stopPropagation();
      if (!event.repeat) onKey(event.key);
    },
    true,
  );
}

/**
 * HELLER at a glance, for the purse on the HUD: tenths at most, and never
 * more than there is. The exact sum is on the receipt at the end of a run.
 */
const glance = (units: bigint) => String(Math.floor((Number(units) * 10) / Number(HELLER)) / 10);

/**
 * HELLER in a figure that moves while it is read, like a falling toll or a
 * growing debt: always one decimal, so the line keeps its length and only
 * its last digit turns.
 */
const running = (units: bigint) => (Number(units) / Number(HELLER)).toFixed(1);

/** A price in hundredths of a percent, as a whole percentage. */
const percent = (bps: bigint) => `${Math.round(Number(bps) / 100)}%`;

/** Minutes and seconds, as on the clock. */
const clock = (seconds: number) => {
  const whole = Math.ceil(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
};

/** How the last run ended, in coins. */
function verdict(session: Session): string {
  const { broughtHome: home, paid, run, player } = session;
  if (home === undefined || !run) return "";
  if (run.endsAtSlot === 0n) return "The room never got down. Your purse is back in your wallet.";
  const fees = session.fees();
  const imps = fees > 0n ? ` His imps took ${coins(fees)} in fees.` : "";
  if (paid) {
    const loan = paid.loan > 0n ? ` and the loan ${coins(paid.loan)}` : "";
    return `You walked out with ${coins(home)} HELLER. The toll cost you ${coins(paid.toll)}${loan}.${imps}${hisCut(session)}`;
  }
  const how = session.slain()
    ? "A rival struck you down"
    : session.health() > 0
      ? "The gate shut on you"
      : "You fell";
  const collected = session.collected();
  const usurer =
    collected > 0n
      ? ` The Usurer had collected ${coins(collected)}.`
      : player && player.borrowed > 0n
        ? " The Usurer was paid first."
        : "";
  return `${how}. ${coins(home)} of your ${coins(run.purse)} HELLER came back.${usurer}${imps}`;
}

/** The last run as its story is told from: how it ended and what the chain paid and took. */
function receiptOf(session: Session): Receipt | undefined {
  const { broughtHome: home, paid, run, player, ticket } = session;
  // A room that never got down has no story.
  if (home === undefined || !run || !player || run.endsAtSlot === 0n) return undefined;
  const ending = paid ? "out" : session.slain() ? "slain" : session.health() > 0 ? "shut" : "fell";
  return {
    ending,
    purse: run.purse,
    home,
    borrowed: player.borrowed,
    collected: session.collected(),
    bounties: player.pledged + player.revenge,
    trophy: ticket && GEAR[ticket.gear].name,
  };
}

/**
 * Returns what lays the last run over the square as the Usurer tells it,
 * with the receipt under it, until the player puts it away. It answers
 * whether the run has a story at all.
 */
function storyCard(session: Session): () => boolean {
  const [page, headline, title, lines, receipt] = [
    element("story"),
    element("story-headline"),
    element("story-title"),
    element("story-lines"),
    element("story-receipt"),
  ];
  const link = element<HTMLAnchorElement>("story-link");
  let told: Story | undefined;
  let toldOf = "";
  // Put away, it stays away until there is another run to tell.
  let read = false;
  const shut = () => {
    read = page.hidden = true;
  };
  const done = element("story-done");
  element("story-shut").addEventListener("click", shut);
  done.addEventListener("click", shut);
  takeKeys(page, (key) => {
    if (key === "Escape") shut();
  });
  element("story-post").addEventListener("click", () => {
    if (!told) return;
    const text = encodeURIComponent(post(told));
    window.open(`https://x.com/intent/post?text=${text}`, "_blank", "noopener");
  });
  element("story-card").addEventListener("click", async () => {
    if (!told) return;
    const save = document.createElement("a");
    [save.href, save.download] = [await card(told), "pawnished-run.png"];
    save.click();
  });
  return () => {
    const bill = session.stage === "over" ? receiptOf(session) : undefined;
    if (!bill) {
      told = undefined;
      read = false;
      page.hidden = true;
      return false;
    }
    if (read) return true;
    if (page.hidden) {
      page.hidden = false;
      // Enter is the way back, unless the player goes for another button first.
      done.focus();
    }
    // The sums of a run that is over do not change. Its pawn ticket is
    // written out a moment after them, and the story is told again with it.
    const of = `${session.address} ${bill.trophy}`;
    if (toldOf !== of || !told) {
      [told, toldOf] = [tell(bill), of];
      write(headline, told.headline);
      headline.style.color = told.colour;
      write(title, told.title);
      lines.replaceChildren(
        ...told.lines.map((line) => {
          const row = document.createElement("p");
          row.textContent = line;
          return row;
        }),
      );
      if (session.address) link.href = explorer(session.address);
    }
    write(receipt, verdict(session));
    return true;
  };
}

/** What the Usurer took of the last run's profit toward the debtor's contract. */
function hisCut(session: Session): string {
  const { cut, player, standings } = session;
  if (!cut || !player) return "";
  const { name } = DEBTORS[player.hero];
  const standing = standings?.[player.hero];
  const redeemed = standing && owing(standing) === 0n ? ` ${name} is redeemed.` : "";
  return ` The Usurer's cut was ${coins(cut)}, toward ${name}'s debt.${redeemed}`;
}

/** What the Usurer says at his stall in town about the chosen debtor's contract. */
function contract(session: Session): string {
  const { name } = DEBTORS[session.chosen];
  const standing = session.standings?.[session.chosen];
  if (!standing) return "";
  const left = owing(standing);
  if (left === 0n) return `${name} is redeemed. I take no cut any more.`;
  if (!standing.opened) {
    return `${name} owes me ${coins(left)} HELLER. Go down once as ${name}, and you can pay it off here.`;
  }
  return `${name} owes me ${coins(left)} of ${coins(standing.debt)} HELLER. I take a tenth of what a run makes, or you pay me here.`;
}

/**
 * Returns what draws how the chosen debtor stands with the Usurer, on their
 * contract in the corner: the heirloom he holds, and how much is paid off.
 */
function contractCard(session: Session): () => void {
  const [card, owes, bar] = [
    element("debtor-contract"),
    element("debtor-owes"),
    element("debtor-repaid"),
  ];
  const picture = element<HTMLImageElement>("debtor-heirloom");
  return () => {
    const { heirloom } = DEBTORS[session.chosen];
    const standing = session.standings?.[session.chosen];
    const redeemed = standing !== undefined && owing(standing) === 0n;
    card.classList.toggle("redeemed", redeemed);
    const file = `/assets/heirlooms/${heirloom.file}_64.png`;
    if (!picture.src.endsWith(file)) picture.src = file;
    const paid = standing
      ? ` ${coins(standing.repaid)} of ${coins(standing.debt)} HELLER paid off.`
      : "";
    write(
      owes,
      redeemed ? `Redeemed. ${heirloom.back}` : `${heirloom.name} is with the Usurer.${paid}`,
    );
    const share = standing ? Number((standing.repaid * 100n) / standing.debt) : 0;
    bar.style.width = `${share}%`;
  };
}

/**
 * Returns what draws the wardrobe on the debtor's card: what of the wallet's
 * pawn tickets they wear into the next run, and a pet. A click changes it.
 * It only shows for a wallet that holds something to wear, and not in a run.
 */
function wardrobe(session: Session): (open: boolean) => void {
  const row = element("debtor-worn");
  const empty = ["Nothing worn", "No pet"];
  const slots = [...row.querySelectorAll("button")].map((button, i) => {
    const slot = i as Slot;
    button.addEventListener("click", () => session.change(slot));
    return {
      slot,
      button,
      picture: button.querySelector("img")!,
      label: button.querySelector("span")!,
    };
  });
  return (open) => {
    let any = false;
    for (const { slot, button, picture, label } of slots) {
      const { fits, wears } = session.wardrobe(slot);
      button.hidden = fits.length === 0;
      any ||= fits.length > 0;
      picture.hidden = !wears;
      if (!wears) {
        write(label, empty[slot]);
        continue;
      }
      const { name, file, does } = GEAR[wears.gear];
      const path = `/assets/tickets/${file}.png`;
      if (!picture.src.endsWith(path)) picture.src = path;
      write(label, `${name}. ${does}`);
    }
    row.hidden = !open || !any;
  };
}

/** Who is at the door of the room the player waits at, and what happens next. */
function atTheDoor(session: Session): string {
  const { run } = session;
  if (!run) return "";
  const [here, seats] = [session.gathered(), seatsOf(run.room)];
  const opensIn = Number(run.openedAt + LOBBY_SECONDS) - Date.now() / 1000;
  const next = session.canStart()
    ? "It goes down when it is full, or when you say so."
    : opensIn > 0
      ? `It goes down when it is full. Anyone may send it in ${clock(opensIn)}.`
      : "Going down…";
  // A seat nobody takes is a bot's. A room for one has none to spare.
  const bots = seats > 1 && here < seats ? " Bots take the seats left empty." : "";
  return `${here} of ${seats} at the door. ${next}${bots}`;
}

/** What a hero with a bounty on their head is told. */
function onYourHead(session: Session): string {
  const bounty = session.bountyOn();
  return bounty > 0n ? `${coins(bounty)} HELLER is on your head.` : "";
}

/** How to put a bounty on the one head the hero can put it on now, if there is one. */
function bountyHint(session: Session): string {
  const rival = session.bountyTarget();
  if (!rival) return "";
  const { name } = DEBTORS[rival.hero];
  return `B · Put ${coins(session.bounty())} HELLER on ${name}'s head`;
}

/** What is said under the screen to a hero who is out while the others play on. */
function watching(session: Session): string {
  const how = session.player?.leftAtSlot
    ? "You are out"
    : session.slain()
      ? "A rival struck you down"
      : "You fell";
  return `${how}. The others play on.`;
}

/** What the Usurer says to a hero at his stall who is not offered a loan. */
function noLoan(session: Session): string {
  const debt = session.debt();
  const call = session.nextCallIn();
  const doubles = call === undefined ? "" : ` It doubles in ${clock(call)}.`;
  if (debt > 0n) return `You owe me ${running(debt)} HELLER. I collect at the gate.${doubles}`;
  if (session.collected() > 0n) return "I have collected. We are even, for this run.";
  return session.health() > 0 ? "My book is closed for this run." : "";
}

/** What the Tollkeeper says to a hero in front of the gate. */
function tollkeeper(session: Session): string {
  const opensIn = session.gateOpensIn();
  if (opensIn > 0) return `The gate opens in ${clock(opensIn)}.`;
  const out = session.wayOut();
  if (!out) return "";
  const usurer = out.debt > 0n ? ` The Usurer takes his ${running(out.debt)}.` : "";
  const dust = out.dust > 0n ? ` I give you ${running(out.dust)} for your dust.` : "";
  const rest =
    out.home < 0n
      ? ` You are ${running(-out.home)} short. Earn it from the slimes, or the gate stays shut.`
      : out.cut > 0n
        ? ` You walk out with ${running(out.home - out.cut)}, after the Usurer's cut of ${running(out.cut)}.`
        : ` You walk out with ${running(out.home)}.`;
  return `The toll is ${running(out.toll)} HELLER.${dust}${usurer}${rest}`;
}

/** What the Merchant says to a hero at his stall. */
function merchant(session: Session): string {
  const paid = session.bid();
  if (paid === 0n) return "Bring me gilded dust and I will pay you for it.";
  const trend = session.rising() ? "It is going up." : "It is going down.";
  return `Dust is at ${percent(session.price())}. ${trend} I pay ${running(paid)} HELLER for yours.`;
}

/**
 * Returns what draws the Merchant's wares: a button for each at his stall,
 * with its price and its number key, and on the belt what the hero carries.
 */
function shop(session: Session): () => void {
  const [shelf, belt] = [element("wares"), element("belt")];
  const picture = (file: string) => {
    const icon = document.createElement("img");
    icon.src = `/assets/wares/${file}.png`;
    icon.alt = "";
    return icon;
  };
  const stock = WARES.map(({ ware, name, file, does, key }, i) => {
    const button = document.createElement("button");
    const label = document.createElement("span");
    button.title = does;
    button.append(picture(file), label);
    button.addEventListener("click", () => session.buy(ware));
    shelf.append(button);

    const carried = document.createElement("span");
    const count = document.createElement("span");
    carried.title = `${name}. ${does}`;
    carried.append(picture(file), count);
    belt.append(carried);
    return { ware, name, key, number: i + 1, button, label, carried, count };
  });
  document.addEventListener("keydown", ({ key, repeat }) => {
    const wanted = stock[Number(key) - 1];
    if (wanted && !repeat && session.atMerchant()) session.buy(wanted.ware);
  });
  return () => {
    for (const { ware, name, key, number, button, label, carried, count } of stock) {
      write(label, `${number} · ${name} · ${coins(session.priceOf(ware))}`);
      button.disabled = !session.canBuy(ware);
      const held = session.carries(ware);
      carried.hidden = held === 0;
      write(count, key ? `${key.toUpperCase()} ×${held}` : "");
    }
    belt.hidden = !session.inRun() || stock.every(({ carried }) => carried.hidden);
  };
}

/** Where something is from the hero, as on a compass. */
function compass(dx: number, dy: number): string {
  const [far, wide] = [Math.abs(dy) > 2 * Math.abs(dx), Math.abs(dx) > 2 * Math.abs(dy)];
  const [north, east] = [dy < 0 ? "north" : "south", dx > 0 ? "east" : "west"];
  return far ? north : wide ? east : `${north}-${east}`;
}

/** The potions, with the key that brews each and the picture of its fragments. */
const POTIONS = [
  { potion: Potion.Healing, key: "f", name: "healing", icon: "icon_fragment_heal_14" },
  { potion: Potion.Haste, key: "g", name: "haste", icon: "icon_fragment_haste_14" },
  { potion: Potion.Strength, key: "h", name: "strength", icon: "icon_fragment_strength_14" },
] as const;

/**
 * What a fragment's chip says: how long its potion still works, the key
 * that brews it, or how many of what it takes are in the bag. Nothing if
 * there is nothing to say.
 */
function chipText(session: Session, potion: Potion, key: string): string {
  const bag = session.fragments();
  if (!bag) return "";
  const left = potion === Potion.Healing ? 0 : session.worksFor(potion);
  if (left > 0) return `${Math.ceil(left)}s`;
  if (session.canBrew(potion)) return key.toUpperCase();
  return bag.potionsLeft > 0 && bag.held[potion] > 0 ? `${bag.held[potion]}/${bag.takes}` : "";
}

const short = (address: string) => `${address.slice(0, 4)}…${address.slice(-4)}`;

/**
 * The line about whose coin is at stake: a guest's, kept in this browser, or
 * that of a wallet the player brought. It can only change between runs.
 */
function showWallet(session: Session): void {
  const row = element("wallet");
  const quiet = (label: string, onClick: () => void) => {
    const button = document.createElement("button");
    button.className = "quiet";
    button.textContent = label;
    button.addEventListener("click", onClick);
    return button;
  };
  const says = (text: string) =>
    Object.assign(document.createElement("span"), { textContent: text });

  /** A field to type in. What is typed stays there: the game hears none of it. */
  const field = (type: string, hint: string, length: number, onEnter: () => void) => {
    const input = Object.assign(document.createElement("input"), { type, placeholder: hint });
    input.maxLength = length;
    input.autocomplete = type === "email" ? "email" : "one-time-code";
    input.addEventListener("keydown", (event) => {
      event.stopPropagation();
      if (event.key === "Enter") onEnter();
    });
    input.addEventListener("keyup", (event) => event.stopPropagation());
    return input;
  };
  /** Runs one step of signing in, and says why if it did not work. */
  const attempt = async (step: () => Promise<void>, failed: string, back: () => void) => {
    row.replaceChildren(says("One moment…"));
    try {
      await step();
    } catch (error) {
      console.warn(error);
      row.replaceChildren(says(failed), quiet("Back", back));
    }
  };
  /** Asks for an address, sends a code there, and signs in whoever types it in. */
  const askEmail = () => {
    const send = () => {
      const address = email.value.trim();
      if (!email.checkValidity() || address === "") return email.focus();
      void attempt(
        async () => {
          await sendCode(address);
          askCode(address);
        },
        "That address took no code.",
        askEmail,
      );
    };
    const email = field("email", "you@example.com", 254, send);
    row.replaceChildren(email, quiet("Send me a code", send), quiet("Stay a guest", draw));
    email.focus();
  };
  const askCode = (address: string) => {
    const enter = () =>
      void attempt(
        async () => {
          const { wallet } = await signIn(address, code.value.trim());
          await session.use(wallet);
          draw();
        },
        "That code did not work.",
        () => askCode(address),
      );
    const code = field("text", "The code from the e-mail", 6, enter);
    code.inputMode = "numeric";
    row.replaceChildren(code, quiet("Sign in", enter), quiet("Stay a guest", draw));
    code.focus();
  };

  const draw = () => {
    const connected = session.connected();
    const email = signedInAs();
    if (connected && email) {
      const leave = () =>
        void signOut()
          .catch(console.warn)
          .then(() => session.use())
          .then(draw);
      return row.replaceChildren(says(`Signed in as ${email}`), quiet("Sign out", leave));
    }
    if (connected) {
      // Whatever the wallet makes of the goodbye, the page lets go of it.
      const leave = () =>
        void disconnect()
          .catch(console.warn)
          .then(() => session.use())
          .then(draw);
      return row.replaceChildren(says(`Wallet ${short(connected)}`), quiet("Disconnect", leave));
    }
    const ways = canSignIn ? [quiet("Sign in", askEmail)] : [];
    row.replaceChildren(says("Playing as a guest"), ...ways, quiet("Connect a wallet", choose));
  };
  /** Offers the wallets this browser has. They are looked up now, as they can turn up late. */
  const choose = () => {
    const found = wallets();
    if (found.length === 0) return row.replaceChildren(says("No Solana wallet in this browser."));
    row.replaceChildren(
      says("Set it to devnet first:"),
      ...found.map((wallet) =>
        quiet(wallet.name, async () => {
          try {
            await session.use(await connect(wallet));
          } catch (error) {
            // Turned down in the wallet, most likely: still a guest.
            console.warn(error);
          }
          draw();
        }),
      ),
      quiet("Stay a guest", draw),
    );
  };
  draw();
}

/** The debt bar flashes for this long before a debt doubles. */
const CALL_WARNING_SECONDS = 10;

/** One loan as a button: what it is, and under it what it means in coins. */
function offerButton(offer: Offer, key: number): HTMLButtonElement {
  const button = document.createElement("button");
  const terms = document.createElement("small");
  terms.textContent =
    `${coins(offer.paid)} in hand · owe about ${coins(offer.owedAtGate)} at the gate · ` +
    `a slime's dust is worth ${coins(offer.dropWithLoan)}, not ${coins(offer.drop)}`;
  button.append(`${key} · Borrow ${coins(offer.amount)}`, terms);
  return button;
}

/**
 * Shows health as a row of hearts, to the half heart and rounded up: nobody
 * alive sees none. Does nothing while the row already shows it.
 */
function showHearts(row: HTMLElement, health: number, full: number): void {
  const halves = Math.ceil((2 * health) / HEART);
  const label = `Health ${halves / 2} of ${full / HEART} hearts`;
  if (row.ariaLabel === label) return;
  row.ariaLabel = label;
  row.replaceChildren(
    ...Array.from({ length: full / HEART }, (_, i) => {
      const heart = document.createElement("i");
      heart.className = halves >= 2 * i + 2 ? "" : halves === 2 * i + 1 ? "half" : "lost";
      return heart;
    }),
  );
}

/**
 * Shows the contract of the debtor who goes down next. The arrows on it, and
 * Q and E, go through the cast while no run is on and no seat is taken. The
 * pick is kept for the next visit.
 */
function showDebtors(session: Session): void {
  const [name, hearts, debt, weapon, says] = [
    element("debtor-name"),
    element("debtor-hearts"),
    element("debtor-debt"),
    element("debtor-weapon"),
    element("debtor-says"),
  ];
  const skill = element("debtor-ability");
  const pick = (hero: Hero) => {
    const debtor = DEBTORS[hero];
    session.chosen = hero;
    localStorage.setItem(HERO_KEY, String(hero));
    write(name, `${debtor.name}, ${debtor.calling}`);
    showHearts(hearts, debtor.health, debtor.health);
    write(debt, debtor.debt);
    write(weapon, debtor.weapon);
    write(skill, `${debtor.ability.name} on C: ${debtor.ability.does}`);
    write(says, `“${debtor.says}”`);
  };
  const cast = Object.keys(DEBTORS).length;
  const turn = (by: number) => {
    if (session.canChoose()) pick((session.chosen + by + cast) % cast);
  };
  element("before").addEventListener("click", () => turn(-1));
  element("after").addEventListener("click", () => turn(1));
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (repeat) return;
    if (key.toLowerCase() === "q") turn(-1);
    if (key.toLowerCase() === "e") turn(1);
  });
  const kept = Number(localStorage.getItem(HERO_KEY));
  pick(kept in DEBTORS ? kept : Hero.Garrick);
}

/** Sets text only when it changed, so the page is not laid out every frame. */
function write(target: HTMLElement, text: string): void {
  if (target.textContent === text) return;
  target.textContent = text;
  // What ends in dots is something the chain is still at, and it breathes to show it.
  target.classList.toggle("waiting", text.endsWith("…"));
}

/**
 * Keeps the bar on top of a run and what lies over the town in step with the
 * session. The town says where in it the hero stands, and `onEnter` is
 * called when the player picks a way down.
 */
export function showHud(session: Session, town: Town, onEnter: () => void): void {
  const [hud, square, door] = [element("hud"), element("town"), element("door")];
  const [descend, ledger, stall] = [element("descend"), element("ledger"), element("stall")];
  const [before, after] = [element("before"), element("after")];
  const [start, invite] = [element("start"), element("invite")];
  const roster = element("roster");
  let listed = "";
  const purseOnSquare = element("held");
  const [hearts, time, purse, note, pocket, status] = [
    element("hearts"),
    element("time"),
    element("heller"),
    element("note"),
    element("pocket"),
    element("status"),
  ];
  const [repay, ticket, terms] = [element("repay"), element("ticket"), element("contract")];
  const showContract = contractCard(session);
  const showStory = storyCard(session);
  const showWardrobe = wardrobe(session);
  const ticketLink = element<HTMLAnchorElement>("ticket-link");
  const ticketPicture = element<HTMLImageElement>("ticket-picture");
  const [ticketName, ticketDoes] = [element("ticket-name"), element("ticket-does")];
  const repayments = REPAYMENTS.map((whole) => {
    const amount = whole === undefined ? undefined : whole * HELLER;
    const button = document.createElement("button");
    button.textContent = whole === undefined ? "Pay it all" : `Pay ${whole}`;
    button.addEventListener("click", () => {
      const standing = session.standings?.[session.chosen];
      if (standing) void session.repay(amount ?? owing(standing));
    });
    return { button, amount };
  });
  repay.append(...repayments.map(({ button }) => button));
  const [debt, owed, bar] = [element("debt"), element("owed"), element("debt-bar")];
  const afterCall = element("debt-next");
  element("debt-line").style.left = `${LIQUIDATION_PERCENT}%`;
  const [pact, line, loans] = [element("pact"), element("pact-line"), element("loans")];
  const [exit, toll, pay] = [
    element("exit"),
    element("exit-line"),
    element<HTMLButtonElement>("pay"),
  ];
  const [trade, bid, sell] = [
    element("trade"),
    element("trade-line"),
    element<HTMLButtonElement>("sell"),
  ];
  const showShop = shop(session);
  const [dust, price, drop] = [element("dust"), element("price"), element("drop")];
  const [way, patience] = [element("way"), element("patience").firstElementChild as HTMLElement];
  const [brew, omen] = [element("brew"), element("omen")];
  const [boss, bossName, bossBar] = [element("boss"), element("boss-name"), element("boss-bar")];
  const [ability, abilityIcon] = [element("ability"), element("ability-icon")];
  const [abilityName, abilityKey] = [element("ability-name"), element("ability-key")];
  let escaped = localStorage.getItem(ESCAPED_KEY) !== null;
  /** When the Hoarder that is about was first seen, on the page's clock. */
  let hoarderSince: number | undefined;
  /** When the first imp of this run was sent after the hero. */
  let dunnedSince: number | undefined;
  /** When the dungeon's master was first seen awake. */
  let masterSince: number | undefined;
  let [found, dropped, foundSince] = [Gear.None, Gear.None, 0];
  let offered = "";
  // A chip for each colour of fragment: its picture and what there is to say about it.
  const chips = POTIONS.map(({ potion, key, name, icon }) => {
    const [chip, picture, says] = [
      document.createElement("span"),
      new Image(),
      document.createElement("span"),
    ];
    picture.src = `/assets/ui/${icon}.png`;
    picture.alt = `${name} fragments`;
    chip.title = `${key.toUpperCase()} brews ${name}`;
    chip.append(picture, says);
    brew.append(chip);
    return { potion, key, chip, says };
  });
  const spent = document.createElement("span");
  spent.textContent = "no more potions";
  brew.append(spent);

  // The dungeon the Tollkeeper lets the player down to: the one they chose last.
  let dungeon: Dungeon = Number(localStorage.getItem(DUNGEON_KEY));
  if (!(dungeon in DUNGEONS)) dungeon = Dungeon.OldMint;
  const ways = (Object.keys(DUNGEONS).map(Number) as Dungeon[]).map((way) => {
    const button = document.createElement("button");
    button.textContent = DUNGEONS[way].name;
    button.addEventListener("click", () => choose(way));
    return { way, button };
  });
  const choose = (chosen: Dungeon) => {
    dungeon = chosen;
    localStorage.setItem(DUNGEON_KEY, String(chosen));
    for (const { way, button } of ways) {
      button.classList.toggle("quiet", way !== chosen);
      button.setAttribute("aria-pressed", String(way === chosen));
    }
  };
  choose(dungeon);
  element("ways").append(...ways.map(({ button }) => button));

  const enter = (room: RoomSize) => {
    onEnter();
    void session.enter(room, dungeon);
  };
  element("rooms").append(
    ...ROOMS.map(([room, name], i) => {
      const button = document.createElement("button");
      button.textContent = `${i + 1} · ${name}`;
      button.addEventListener("click", () => enter(room));
      return button;
    }),
  );
  document.addEventListener("keydown", ({ key, repeat }) => {
    const way = ROOMS[Number(key) - 1];
    if (way && !repeat && !descend.hidden) enter(way[0]);
  });
  write(
    element("stake"),
    `Every run stakes ${coins(PURSE)} HELLER. In a duel, a squad or a room of 8 you meet whoever else is waiting.`,
  );
  start.addEventListener("click", () => {
    onEnter();
    void session.start();
  });
  showWallet(session);
  showDebtors(session);
  element("turn-back").addEventListener("click", () => void session.leaveLobby());
  invite.addEventListener("click", async () => {
    const link = new URL(location.href);
    link.search = new URLSearchParams({ room: session.door() ?? "" }).toString();
    await navigator.clipboard.writeText(link.href);
    invite.textContent = "Copied";
    setTimeout(() => (invite.textContent = "Copy invitation"), 1500);
  });
  // A loan is signed with its number key or a click. E pays the toll at the
  // gate and sells the dust at the Merchant's. Q throws coins at the Usurer,
  // B puts a bounty on a rival's head and F, G and H brew the potions.
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (repeat) return;
    const offer = session.offers()[Number(key) - 1];
    if (offer) session.borrow(offer.amount);
    if (key.toLowerCase() === "q") session.throwCoins();
    if (key.toLowerCase() === "b") session.placeBounty();
    const brews = POTIONS.find((potion) => potion.key === key.toLowerCase());
    if (brews && escaped) session.brew(brews.potion);
    if (key.toLowerCase() !== "e") return;
    session.walkOut();
    session.sell();
  });
  pay.addEventListener("click", () => session.walkOut());
  sell.addEventListener("click", () => session.sell());

  /** The Usurer's panel, while the hero stands at his stall. */
  const deal = () => {
    const offers = session.offers();
    const words =
      offers.length > 0
        ? `Short of coin? Sign here. When the gate opens I call it in: my imps come for your purse, and the debt doubles every ${Math.round(session.callInEvery())} seconds.`
        : noLoan(session);
    pact.hidden = !session.atStall() || words === "";
    if (pact.hidden) return;
    write(line, words);
    // The buttons are only made anew when the loans on offer change, not as their interest ticks.
    const now = offers.map((offer) => offer.amount).join();
    if (now !== offered) {
      offered = now;
      loans.replaceChildren(
        ...offers.map((offer, i) => {
          const button = offerButton(offer, i + 1);
          button.addEventListener("click", () => session.borrow(offer.amount));
          return button;
        }),
      );
    }
  };

  /** The Merchant's panel, while the hero stands at his stall. */
  const haggle = () => {
    showShop();
    trade.hidden = !session.atMerchant() || session.health() === 0;
    if (trade.hidden) return;
    write(bid, merchant(session));
    sell.hidden = session.bid() === 0n;
  };

  /** The Tollkeeper's panel, while the hero stands in front of the gate. */
  const leave = () => {
    const words = session.atGate() ? tollkeeper(session) : "";
    exit.hidden = words === "";
    if (exit.hidden) return;
    write(toll, words);
    pay.hidden = (session.wayOut()?.home ?? -1n) < 0n;
  };

  /**
   * News of the dungeon, one thing at a time: its master waking, a
   * Hoarder that woke, the first imp sent after the hero, the Usurer's
   * patience running out, coins a Pinchbat holds, or else what the room
   * owes him.
   */
  const news = (): string => {
    const find = session.player?.find ?? Gear.None;
    if (find !== found) [dropped, found, foundSince] = [found, find, performance.now()];
    if (find !== Gear.None && performance.now() - foundSince < NEWS_SECONDS * 1000) {
      // The hammer needs both hands: what a chest held is left behind for it.
      if (dropped !== Gear.None) {
        return `You drop ${GEAR[dropped].name}. ${GEAR[find].name} needs both hands.`;
      }
      return `You found ${GEAR[find].name}. Carry it out, and its pawn ticket is yours.`;
    }
    const dungeon = session.run?.dungeon ?? Dungeon.OldMint;
    const master = session.master()?.monster;
    masterSince = master ? (masterSince ?? performance.now()) : undefined;
    if (master && performance.now() - masterSince! < NEWS_SECONDS * 1000) {
      const where = compass(master.x - session.hero.x, master.y - session.hero.y);
      return `${DUNGEONS[dungeon].master} is awake to the ${where}. ${MASTER_NEWS[dungeon].awake}`;
    }
    if ((session.masterWakesIn() ?? Infinity) <= MASTER_WARNING_SECONDS) {
      return MASTER_NEWS[dungeon].stirs;
    }
    if (session.moonIsUp()) return "The moon is up. The Werewolves have gone mad under it.";
    const hoarder = session.hoarder();
    hoarderSince = hoarder ? (hoarderSince ?? performance.now()) : undefined;
    if (hoarder && performance.now() - hoarderSince! < NEWS_SECONDS * 1000) {
      const where = compass(hoarder.x - session.hero.x, hoarder.y - session.hero.y);
      return `A Hoarder woke to the ${where}.${escaped ? " It sheds fragments." : ""}`;
    }
    // Said once a run: the imps that follow the first are no news.
    const open = session.gateOpensIn() === 0;
    if (!open) dunnedSince = undefined;
    else if (session.dunned()) dunnedSince ??= performance.now();
    if (dunnedSince !== undefined && performance.now() - dunnedSince < NEWS_SECONDS * 1000) {
      return "The Usurer has sent an imp after you. Every blow it lands takes a fee.";
    }
    if (open && session.gateOpenFor() < NEWS_SECONDS) {
      return "His patience is gone. The dungeon wakes.";
    }
    const stolen = session.stolen();
    if (stolen > 0n) {
      return `A Pinchbat has ${coins(stolen)} of your HELLER. Kill it to get them back.`;
    }
    if (open) return "";
    const owed = session.roomOwes();
    return owed > 0n ? `The room owes ${coins(owed)}. The dungeon stirs.` : "";
  };

  /** A square for each of the others: dim once they have fallen, hollow once they are out. */
  const others = () => {
    const rivals = session.rivals().map((rival) => ({
      colour: SEAT_COLOURS[rival.seat],
      state: rival.leftAtSlot ? "gone" : session.healthOf(rival) === 0 ? "fallen" : "",
    }));
    const now = JSON.stringify(rivals);
    if (now === listed) return;
    listed = now;
    roster.replaceChildren(
      ...rivals.map(({ colour, state }) => {
        const square = document.createElement("i");
        square.className = state;
        square.style.setProperty("--seat", `#${colour.toString(16)}`);
        return square;
      }),
    );
  };

  const draw = () => {
    // The run stays on screen while it is brought home, so the last blow can be seen.
    const inRun = session.inRun();
    hud.hidden = !inRun;
    square.hidden = inRun;
    if (inRun) {
      const out = session.isWatching();
      const playing = session.stage === "playing" && !out;
      const chest = playing && session.chest() && !session.picks() ? "E · Open the chest" : "";
      // What is on the hero's own head, and the one head they can put a bounty on.
      const heads = [playing ? onYourHead(session) : "", bountyHint(session)];
      const bounties = heads.filter(Boolean).join(" ");
      const hint = chest || bounties;
      status.hidden = playing && hint === "";
      write(status, out ? `${watching(session)} ${bounties}`.trim() : hint || session.note);
      // Whoever is out and watches sees how he fares, too.
      const master = session.stage === "playing" ? session.master() : undefined;
      boss.hidden = !master;
      if (master) {
        write(bossName, DUNGEONS[session.run!.dungeon].master);
        bossBar.style.width = `${Math.ceil(master.left * 100)}%`;
      }
      others();
      showHearts(hearts, session.health(), session.fullHealth());
      // The clock stops where the run ended.
      if (session.stage === "playing") {
        write(time, clock(session.secondsLeft()));
        const opensIn = session.gateOpensIn();
        write(way, opensIn > 0 ? `gate in ${clock(opensIn)}` : `toll ${running(session.toll())}`);
      }
      write(purse, glance(session.carried()));
      // Whoever wants it to the cent points at it.
      const exact = `${coins(session.carried())} HELLER`;
      if (purse.title !== exact) purse.title = exact;
      const fetches = session.bid();
      write(dust, fetches > 0n ? `dust ${running(fetches)}` : "no dust");
      write(drop, `kill +${running(session.killPays())}`);
      patience.style.width = `${Math.round(session.patience() * 100)}%`;
      const brews = escaped && session.stage === "playing" && !out;
      for (const { potion, key, chip: shownAs, says } of chips) {
        const text = brews ? chipText(session, potion, key) : "";
        shownAs.hidden = text === "";
        write(says, text);
        shownAs.classList.toggle("ready", brews && session.canBrew(potion));
      }
      spent.hidden = !brews || (session.fragments()?.potionsLeft ?? 1) > 0;
      brew.hidden = spent.hidden && chips.every(({ chip }) => chip.hidden);
      ability.hidden = !playing || !session.player;
      if (!ability.hidden) {
        const { hero } = session.player!;
        const rest = session.abilityRest();
        // The pictures stand in a row, in the order of the heroes.
        abilityIcon.style.backgroundPositionX = `${(hero * 100) / 7}%`;
        write(abilityName, DEBTORS[hero].ability.name);
        write(abilityKey, rest > 0 ? `${Math.ceil(rest)} s` : "C");
        ability.classList.toggle("ready", rest === 0);
      }
      const word = session.stage === "playing" ? news() : "";
      omen.hidden = word === "";
      write(omen, word);
      const rising = session.rising();
      write(price, `${percent(session.price())} ${rising ? "▲" : "▼"}`);
      price.className = rising ? "rising" : "falling";
      const owes = session.debt();
      const hunted = session.hunted();
      debt.hidden = owes === 0n && !hunted;
      debt.classList.toggle("hunted", hunted);
      if (hunted) {
        // The debt is settled. What is left is to stay ahead of him.
        const throws = session.throwsLeft();
        const coinsLeft = throws > 0 ? ` · Q throws coins (${throws})` : "";
        const left = clock(session.chaseLeft());
        write(owed, `he took ${coins(session.collected())} · he is coming · ${left}${coinsLeft}`);
        debt.classList.remove("calling");
        bar.style.width = afterCall.style.width = "100%";
      } else if (owes > 0n) {
        const call = session.nextCallIn();
        const next = call === undefined ? "" : ` · doubles in ${clock(call)}`;
        write(owed, `owes ${running(owes)}${next}`);
        debt.classList.toggle("calling", call !== undefined && call <= CALL_WARNING_SECONDS);
        // The bar is the debt as a share of what the hero carries, and behind
        // it, fainter, where the next call will put it.
        const share = (amount: bigint) =>
          `${Math.round(Math.min(1, Number(amount) / Number(session.carried())) * 100)}%`;
        bar.style.width = share(owes);
        afterCall.style.width = share(call === undefined ? owes : 2n * owes);
      }
      // Nobody deals with a hero who is out.
      if (out) pact.hidden = trade.hidden = exit.hidden = true;
      else {
        deal();
        haggle();
        leave();
      }
    }
    // Each station of the town has its panel, for whoever stands at it
    // between runs. They are shut during a run too, so that the number keys
    // of the gate do nothing down below.
    const at = inRun ? undefined : town.station;
    const free = session.canChoose();
    descend.hidden = at !== "gate" || !free;
    ledger.hidden = at !== "usurer";
    stall.hidden = at !== "merchant";
    showWardrobe(!inRun && session.canChoose());
    if (!inRun) {
      pact.hidden = trade.hidden = exit.hidden = true;
      const [over, waiting] = [session.stage === "over", session.stage === "waiting"];
      if (over && session.paid && !escaped) {
        escaped = true;
        localStorage.setItem(ESCAPED_KEY, "1");
      }
      door.hidden = !waiting;
      start.hidden = !session.canStart();
      const wayDown = town.ready
        ? "The gate at the top of the square leads down."
        : "The square is coming into view…";
      // A run that is over is told as a story. Only one that never got down is a line here.
      const storied = showStory();
      const word =
        over && !storied
          ? verdict(session)
          : waiting && !session.note
            ? atTheDoor(session)
            : session.note || (at || !free ? "" : wayDown);
      // Whoever has taken a seat goes down as the debtor they took it with.
      before.style.visibility = after.style.visibility = free ? "" : "hidden";
      note.hidden = word === "";
      write(note, word);
      const held = session.pocket;
      purseOnSquare.hidden = held === undefined;
      if (held !== undefined) write(purseOnSquare, `${coins(held)} HELLER`);
      write(
        pocket,
        `${held === undefined ? "" : `${coins(held)} HELLER in your wallet. `}Whoever comes with none is fronted a purse.`,
      );
      element("wallet").hidden = !session.canChangeWallet();
      showContract();
      write(terms, contract(session));
      const standing = session.standings?.[session.chosen];
      const left = standing ? owing(standing) : 0n;
      repay.hidden = !free || !standing?.opened || left === 0n;
      repayments.forEach(({ button, amount }) => {
        const sum = amount === undefined || amount > left ? left : amount;
        button.disabled = (held ?? 0n) < sum;
      });
      ticket.hidden = !session.ticket;
      if (session.ticket) {
        const { name, file, does } = GEAR[session.ticket.gear];
        const path = `/assets/tickets/${file}.png`;
        if (!ticketPicture.src.endsWith(path)) ticketPicture.src = path;
        write(ticketName, `You carried out ${name}.`);
        write(ticketDoes, does);
        ticketLink.href = explorer(session.ticket.mint);
      }
    }
    requestAnimationFrame(draw);
  };
  draw();
}
