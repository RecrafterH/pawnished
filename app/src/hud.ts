import { seatsOf } from "./chain/lobbies";
import { PURSE, type Offer, type Session } from "./chain/session";
import { SEAT_COLOURS } from "./game/seats";
import { connect, disconnect, wallets } from "./wallet";
import {
  H_E_L_L_E_R as HELLER,
  LIQUIDATION_PERCENT,
  LOBBY_SECONDS,
  PLAYER_HEALTH,
  RoomSize,
} from "./generated";

/** Health comes in tenths of a heart. */
const HEARTS = PLAYER_HEALTH / 10;

/** The ways down, as the buttons name them. */
const ROOMS: [RoomSize, string][] = [
  [RoomSize.Solo, "Alone"],
  [RoomSize.Duel, "Duel"],
  [RoomSize.Squad, "Squad of 4"],
  [RoomSize.Full, "Room of 8"],
];

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** HELLER as the player reads it: whole coins, cents only when there are some. */
const coins = (units: bigint) => String(Math.round((Number(units) / Number(HELLER)) * 100) / 100);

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
  if (paid) {
    const loan = paid.loan > 0n ? ` and the loan ${coins(paid.loan)}` : "";
    return `You walked out with ${coins(home)} HELLER. The toll cost you ${coins(paid.toll)}${loan}.`;
  }
  if (session.seized()) return "The Usurer caught you. He took everything.";
  const how = session.slain()
    ? "A rival struck you down"
    : session.health() > 0
      ? "The gate shut on you"
      : "You fell";
  const usurer = player && player.borrowed > 0n ? " The Usurer was paid first." : "";
  return `${how}. ${coins(home)} of your ${coins(run.purse)} HELLER came back.${usurer}`;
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
  return `${here} of ${seats} at the door. ${next}`;
}

/** What is said under the screen to a hero who is out while the others play on. */
function watching(session: Session): string {
  const how = session.player?.leftAtSlot
    ? "You are out"
    : session.seized()
      ? "The Usurer caught you"
      : session.slain()
        ? "A rival struck you down"
        : "You fell";
  return `${how}. The others play on.`;
}

/** What the Usurer says to a hero at his stall who is not offered a loan. */
function noLoan(session: Session): string {
  const debt = session.debt();
  if (debt > 0n) return `You owe me ${running(debt)} HELLER. I collect at the gate.`;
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
      ? ` You are ${running(-out.home)} short.`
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

  const draw = () => {
    const connected = session.connected();
    if (connected) {
      // Whatever the wallet makes of the goodbye, the page lets go of it.
      const leave = () =>
        void disconnect()
          .catch(console.warn)
          .then(() => session.use())
          .then(draw);
      return row.replaceChildren(says(`Wallet ${short(connected)}`), quiet("Disconnect", leave));
    }
    row.replaceChildren(says("Playing as a guest"), quiet("Connect a wallet", choose));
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

/** Sets text only when it changed, so the page is not laid out every frame. */
function write(target: HTMLElement, text: string): void {
  if (target.textContent !== text) target.textContent = text;
}

/**
 * Keeps the bar on top and the gate screen in step with the session.
 * `onEnter` is called when the player picks a way down.
 */
export function showHud(session: Session, onEnter: () => void): void {
  const [hud, gate, rooms, door] = [
    element("hud"),
    element("gate"),
    element("rooms"),
    element("door"),
  ];
  const [start, invite] = [element("start"), element("invite")];
  const roster = element("roster");
  let listed = "";
  const [hearts, time, purse, note, pocket, status] = [
    element("hearts"),
    element("time"),
    element("heller"),
    element("note"),
    element("pocket"),
    element("status"),
  ];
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
  const [dust, price] = [element("dust"), element("price")];
  const way = element("way");
  let offered = "";
  const heart = element<HTMLTemplateElement>("heart").content;
  for (let i = 0; i < HEARTS; i++) hearts.append(heart.cloneNode(true));
  let shown = -1;

  rooms.firstElementChild!.append(
    ...ROOMS.map(([room, name]) => {
      const button = document.createElement("button");
      button.textContent = name;
      button.addEventListener("click", () => {
        onEnter();
        void session.enter(room);
      });
      return button;
    }),
  );
  write(
    element("stake"),
    `Every run stakes ${coins(PURSE)} HELLER. In a duel, a squad or a room of 8 you meet whoever else is waiting.`,
  );
  start.addEventListener("click", () => {
    onEnter();
    void session.start();
  });
  showWallet(session);
  element("turn-back").addEventListener("click", () => void session.leaveLobby());
  invite.addEventListener("click", async () => {
    const link = new URL(location.href);
    link.search = new URLSearchParams({ room: session.door() ?? "" }).toString();
    await navigator.clipboard.writeText(link.href);
    invite.textContent = "Copied";
    setTimeout(() => (invite.textContent = "Copy invitation"), 1500);
  });
  // A loan is signed with its number key or a click. E pays the toll at the
  // gate and sells the dust at the Merchant's. Q throws coins at the Usurer.
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (repeat) return;
    const offer = session.offers()[Number(key) - 1];
    if (offer) session.borrow(offer.amount);
    if (key.toLowerCase() === "q") session.throwCoins();
    if (key.toLowerCase() !== "e") return;
    session.walkOut();
    session.sell();
  });
  pay.addEventListener("click", () => session.walkOut());
  sell.addEventListener("click", () => session.sell());

  /** The Usurer's panel, while the hero stands at his stall. */
  const deal = () => {
    const offers = session.offers();
    const words = offers.length > 0 ? "Short of coin? Sign here." : noLoan(session);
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
    const inRun = session.stage === "playing" || session.stage === "leaving";
    hud.hidden = !inRun;
    gate.hidden = inRun;
    if (inRun) {
      const out = session.isWatching();
      status.hidden = session.stage === "playing" && !out;
      write(status, out ? watching(session) : session.note);
      others();
      const left = Math.ceil(session.health() / 10);
      if (left !== shown) {
        shown = left;
        hearts.ariaLabel = `Health ${left} of ${HEARTS} hearts`;
        [...hearts.children].forEach((child, i) => child.classList.toggle("lost", i >= left));
      }
      // The clock stops where the run ended.
      if (session.stage === "playing") {
        write(time, clock(session.secondsLeft()));
        const opensIn = session.gateOpensIn();
        write(way, opensIn > 0 ? `gate in ${clock(opensIn)}` : `toll ${running(session.toll())}`);
      }
      write(purse, coins(session.carried()));
      const fetches = session.bid();
      write(dust, fetches > 0n ? `dust ${running(fetches)}` : "no dust");
      const rising = session.rising();
      write(price, `${percent(session.price())} ${rising ? "▲" : "▼"}`);
      price.className = rising ? "rising" : "falling";
      const owes = session.debt();
      debt.hidden = owes === 0n;
      if (owes > 0n) {
        const hunted = session.hunted();
        const call = session.nextCallIn();
        const throws = session.throwsLeft();
        const next = hunted
          ? ` · he is coming${throws > 0 ? ` · Q throws coins (${throws})` : ""}`
          : call === undefined || session.gateOpensIn() > 0
            ? ""
            : ` · doubles in ${clock(call)}`;
        write(owed, `owes ${running(owes)}${next}`);
        debt.classList.toggle("hunted", hunted);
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
    } else {
      pact.hidden = trade.hidden = exit.hidden = true;
      const [over, waiting] = [session.stage === "over", session.stage === "waiting"];
      rooms.hidden = session.stage !== "idle" && !over;
      door.hidden = !waiting;
      start.hidden = !session.canStart();
      write(
        note,
        over ? verdict(session) : waiting && !session.note ? atTheDoor(session) : session.note,
      );
      const held = session.pocket;
      write(pocket, held === undefined ? "" : `${coins(held)} HELLER in your wallet`);
      element("wallet").hidden = !session.canChangeWallet();
    }
    requestAnimationFrame(draw);
  };
  draw();
}
