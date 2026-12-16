import type { Session } from "./chain/session";
import { H_E_L_L_E_R as HELLER, PLAYER_HEALTH } from "./generated";

/** Health comes in tenths of a heart. */
const HEARTS = PLAYER_HEALTH / 10;

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** HELLER as the player reads it: whole coins, cents only when there are some. */
const coins = (units: bigint) => String(Math.round((Number(units) / Number(HELLER)) * 100) / 100);

/** How the last run ended, in coins. */
function verdict(session: Session): string {
  const home = session.broughtHome;
  const purse = session.run?.purse;
  if (home === undefined || purse === undefined) return "";
  // Only a hero who fell comes back with less than they staked.
  return home >= purse
    ? `You brought home ${coins(home)} HELLER.`
    : `You fell. ${coins(home)} of your ${coins(purse)} HELLER came back.`;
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
  const heart = element<HTMLTemplateElement>("heart").content;
  for (let i = 0; i < HEARTS; i++) hearts.append(heart.cloneNode(true));
  let shown = -1;

  enter.addEventListener("click", () => {
    onEnter();
    void session.enter();
  });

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
        const seconds = Math.ceil(session.secondsLeft());
        write(time, `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`);
      }
      // What the hero carries: the purse they staked and what they have won.
      write(purse, coins((session.run?.purse ?? 0n) + (session.player?.heller ?? 0n)));
    } else {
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
