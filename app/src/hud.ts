import type { Session } from "./chain/session";
import { H_E_L_L_E_R as HELLER, PLAYER_HEALTH } from "./generated";

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const heller = (units: bigint) => `${(Number(units) / Number(HELLER)).toFixed(2)} HELLER`;

/** Sets text only when it changed, so the page is not laid out every frame. */
function write(target: HTMLElement, text: string): void {
  if (target.textContent !== text) target.textContent = text;
}

/** Keeps the bar on top and the gate screen in step with the session. */
export function showHud(session: Session): void {
  const [hud, gate, enter] = [element("hud"), element("gate"), element<HTMLButtonElement>("enter")];
  const [health, time, purse, note] = [
    element("health"),
    element("time"),
    element("heller"),
    element("note"),
  ];
  enter.addEventListener("click", () => void session.enter());

  const draw = () => {
    const playing = session.stage === "playing";
    hud.hidden = !playing;
    gate.hidden = playing;
    if (playing) {
      const seconds = Math.ceil(session.secondsLeft());
      write(health, `Health ${session.health() / 10} / ${PLAYER_HEALTH / 10}`);
      write(time, `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`);
      write(purse, heller(session.player?.heller ?? 0n));
    } else {
      const over = session.stage === "over";
      enter.hidden = session.stage !== "idle" && !over;
      write(enter, over ? "Go down again" : "Enter the Old Mint");
      write(
        note,
        over && session.winnings !== undefined
          ? `You brought home ${heller(session.winnings)}.`
          : session.note,
      );
    }
    requestAnimationFrame(draw);
  };
  draw();
}
