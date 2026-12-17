import type { Offer, Session } from "./chain/session";
import { H_E_L_L_E_R as HELLER, LIQUIDATION_PERCENT, PLAYER_HEALTH } from "./generated";

/** Health comes in tenths of a heart. */
const HEARTS = PLAYER_HEALTH / 10;

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** HELLER as the player reads it: whole coins, cents only when there are some. */
const coins = (units: bigint) => String(Math.round((Number(units) / Number(HELLER)) * 100) / 100);

/** Minutes and seconds, as on the clock. */
const clock = (seconds: number) => {
  const whole = Math.ceil(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
};

/** How the last run ended, in coins. */
function verdict(session: Session): string {
  const { broughtHome: home, paid, run, player } = session;
  if (home === undefined || !run) return "";
  if (paid) {
    const loan = paid.loan > 0n ? ` and the loan ${coins(paid.loan)}` : "";
    return `You walked out with ${coins(home)} HELLER. The toll cost you ${coins(paid.toll)}${loan}.`;
  }
  if (session.seized()) return "The Usurer caught you. He took everything.";
  const how = session.health() > 0 ? "The gate shut on you" : "You fell";
  const usurer = player && player.borrowed > 0n ? " The Usurer was paid first." : "";
  return `${how}. ${coins(home)} of your ${coins(run.purse)} HELLER came back.${usurer}`;
}

/** What the Usurer says to a hero at his stall who is not offered a loan. */
function noLoan(session: Session): string {
  const debt = session.debt();
  if (debt > 0n) return `You owe me ${coins(debt)} HELLER. I collect at the gate.`;
  return session.health() > 0 ? "My book is closed for this run." : "";
}

/** What the Tollkeeper says to a hero in front of the gate. */
function tollkeeper(session: Session): string {
  const opensIn = session.gateOpensIn();
  if (opensIn > 0) return `The gate opens in ${clock(opensIn)}.`;
  const out = session.wayOut();
  if (!out) return "";
  const usurer = out.debt > 0n ? ` The Usurer takes his ${coins(out.debt)}.` : "";
  const rest =
    out.home < 0n
      ? ` You are ${coins(-out.home)} short.`
      : ` You walk out with ${coins(out.home)}.`;
  return `The toll is ${coins(out.toll)} HELLER.${usurer}${rest}`;
}

/** One loan as a button: what it is, and under it what it means in coins. */
function offerButton(offer: Offer, key: number): HTMLButtonElement {
  const button = document.createElement("button");
  const terms = document.createElement("small");
  terms.textContent =
    `${coins(offer.paid)} in hand · owe about ${coins(offer.owedAtGate)} at the gate · ` +
    `slimes pay ${coins(offer.dropWithLoan)}, not ${coins(offer.drop)}`;
  button.append(`${key} · Borrow ${coins(offer.amount)}`, terms);
  return button;
}

/** Sets text only when it changed, so the page is not laid out every frame. */
function write(target: HTMLElement, text: string): void {
  if (target.textContent !== text) target.textContent = text;
}

/**
 * Keeps the bar on top and the gate screen in step with the session.
 * `onEnter` is called when the player presses the button.
 */
export function showHud(session: Session, onEnter: () => void): void {
  const [hud, gate, enter] = [element("hud"), element("gate"), element<HTMLButtonElement>("enter")];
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
  const way = element("way");
  let offered = "";
  const heart = element<HTMLTemplateElement>("heart").content;
  for (let i = 0; i < HEARTS; i++) hearts.append(heart.cloneNode(true));
  let shown = -1;

  enter.addEventListener("click", () => {
    onEnter();
    void session.enter();
  });
  // A loan is signed with its number key or a click, and the toll is paid with E.
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (repeat) return;
    const offer = session.offers()[Number(key) - 1];
    if (offer) session.borrow(offer.amount);
    if (key.toLowerCase() === "e") session.walkOut();
  });
  pay.addEventListener("click", () => session.walkOut());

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

  /** The Tollkeeper's panel, while the hero stands in front of the gate. */
  const leave = () => {
    const words = session.atGate() ? tollkeeper(session) : "";
    exit.hidden = words === "";
    if (exit.hidden) return;
    write(toll, words);
    pay.hidden = (session.wayOut()?.home ?? -1n) < 0n;
  };

  const draw = () => {
    // The run stays on screen while it is brought home, so the last blow can be seen.
    const inRun = session.stage === "playing" || session.stage === "leaving";
    hud.hidden = !inRun;
    gate.hidden = inRun;
    if (inRun) {
      status.hidden = session.stage === "playing";
      write(status, session.note);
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
        write(way, opensIn > 0 ? `gate in ${clock(opensIn)}` : `toll ${coins(session.toll())}`);
      }
      write(purse, coins(session.carried()));
      const owes = session.debt();
      debt.hidden = owes === 0n;
      if (owes > 0n) {
        const hunted = session.hunted();
        const call = session.nextCallIn();
        const next = hunted
          ? " · he is coming"
          : call === undefined || session.gateOpensIn() > 0
            ? ""
            : ` · doubles in ${clock(call)}`;
        write(owed, `owes ${coins(owes)}${next}`);
        debt.classList.toggle("hunted", hunted);
        // The bar is the debt as a share of what the hero carries, and behind
        // it, fainter, where the next call will put it.
        const share = (amount: bigint) =>
          `${Math.round(Math.min(1, Number(amount) / Number(session.carried())) * 100)}%`;
        bar.style.width = share(owes);
        afterCall.style.width = share(call === undefined ? owes : 2n * owes);
      }
      deal();
      leave();
    } else {
      pact.hidden = exit.hidden = true;
      const over = session.stage === "over";
      enter.hidden = session.stage !== "idle" && !over;
      write(enter, over ? "Go down again" : "Enter the Old Mint");
      write(note, over ? verdict(session) : session.note);
      const held = session.pocket;
      write(pocket, held === undefined ? "" : `${coins(held)} HELLER in your wallet`);
    }
    requestAnimationFrame(draw);
  };
  draw();
}
