import { coins } from "./chain/heller";
import { DUNGEONS, seated } from "./chain/lobbies";
import type { Session } from "./chain/session";
import { KEPT_ON_DEATH_PERCENT, LIQUIDATION_PERCENT, LOAN_PURSES } from "./generated";
import { clock } from "./hud";

/** After this long the screen owns up to the wait and offers a way on. */
const SLOW_MS = 8000;
const TIP_KEY = "pawnished.tip";

/** What is said under the wait. Every line holds for the rules as they are. */
const TIPS: { usurer?: true; text: string }[] = [
  {
    usurer: true,
    text: `Borrow up to ${LOAN_PURSES === 2n ? "twice" : `${LOAN_PURSES} times`} your purse. I only ask a little interest.`,
  },
  {
    usurer: true,
    text: "Once the gate is open I call my loans in. Your debt doubles. Then doubles again.",
  },
  { usurer: true, text: `Owe me ${LIQUIDATION_PERCENT}% of what you carry and I come to collect.` },
  { usurer: true, text: "Loans close when the gate opens. Borrow early, leave early." },
  { text: "The toll falls the longer you wait. So does your time." },
  { text: "Every sale pushes its price down. Sell before the others do." },
  { text: "Imps take coins, not debt. One blow stops one." },
  { text: "When time is up the hounds are loosed, and the toll climbs." },
  { text: `Fall, and you keep ${KEPT_ON_DEATH_PERCENT}% of your purse.` },
  { text: "The pawn tickets you own are never at risk. Coins are." },
];

/** A tip, and never the one shown last. */
function tip(): (typeof TIPS)[number] {
  const last = Number(sessionStorage.getItem(TIP_KEY) ?? -1);
  let at = Math.floor(Math.random() * (TIPS.length - 1));
  if (at >= last && last >= 0) at += 1;
  sessionStorage.setItem(TIP_KEY, String(at));
  return TIPS[at];
}

/** A figure of the run and the word it goes with, and the mark some carry. */
type Part = [figure: string, word: string, mark?: "held" | "debt"];

/**
 * The screen over the game until there is something to look at: the square
 * being opened, the run the player was in being found again, or the way
 * down to a new one. The page has it up before any script runs. This fills
 * it in, and brings it back for every way down.
 */
export function showLoading(rejoins: boolean): {
  tell(session: Session): void;
  descend(): void;
  lift(): void;
} {
  const find = (id: string) => document.getElementById(id)!;
  const [screen, place, state] = [find("loading"), find("loading-place"), find("loading-state")];
  const [said, slow, status] = [find("loading-tip"), find("loading-slow"), find("loading-status")];
  const scene = find("loading-scene") as HTMLImageElement;
  // A run the browser remembers may be long over, so nothing is said of
  // one, and no dungeon is named, until it is found.
  let mode: "square" | "rejoin" | "down" = "square";
  let late: ReturnType<typeof setTimeout> | undefined;
  /** Set once the player has sent a slow screen away, until the wait it was for is over. */
  let sentAway = false;
  let shown = "";

  const raise = () => {
    const { usurer, text } = tip();
    const who = document.createElement("b");
    who.textContent = usurer ? "The Usurer: " : "Tip: ";
    said.classList.toggle("usurer", !!usurer);
    said.replaceChildren(who, text);
    [said.hidden, slow.hidden, screen.hidden] = [false, true, false];
    screen.classList.toggle("rejoin", mode !== "square");
    // A run that is rejoined is named by whoever found it.
    if (mode === "down") status.textContent = "Going down";
    // True of a run: the dungeon is played on the rollup whether or not this page looks on.
    find("loading-late").textContent =
      "Taking longer than usual." + (mode === "rejoin" ? " Your run keeps going without you." : "");
    // There is no square to go back to while it is the square that is waited for.
    find("loading-square").hidden = mode === "square";
    clearTimeout(late);
    late = setTimeout(() => ([said.hidden, slow.hidden] = [true, false]), SLOW_MS);
  };
  const lower = () => {
    clearTimeout(late);
    screen.hidden = true;
  };
  /** Names the dungeon and puts its picture up. */
  const set = (dungeon: number) => {
    // What the browser kept may be no dungeon at all.
    const known: Partial<Record<number, { name: string; files: string }>> = DUNGEONS;
    const { name, files } = known[dungeon] ?? {};
    if (!name || place.textContent === name) return;
    place.textContent = name;
    scene.src = `/assets/ui/loading/loading_${files}_480x270.png`;
  };
  raise();
  find("loading-again").onclick = () => location.reload();
  // The run is not given up: once it is found the page goes down to it by itself.
  find("loading-square").onclick = () => {
    sentAway = true;
    lower();
  };

  return {
    lift() {
      sentAway = false;
      if (!screen.hidden) lower();
    },
    descend() {
      if (!screen.hidden || sentAway) return;
      mode = "down";
      place.textContent = shown = "";
      state.replaceChildren();
      raise();
    },
    tell(session) {
      const run = session.run ?? session.heading;
      if (!run || screen.hidden) return;
      if (mode === "square") {
        if (!rejoins) return;
        mode = "rejoin";
        raise();
      }
      // Only a run that is still being played is rejoined. One that ended is
      // closed here, and one that has not gone down yet is still a room.
      if (mode === "rejoin") {
        status.textContent =
          session.stage === "playing"
            ? "Rejoining your run"
            : session.stage === "waiting"
              ? "Back to your room"
              : session.stage === "leaving" || session.stage === "over"
                ? "Closing your last run"
                : "Finding your last run";
        // Only a run that is being played goes on without its player.
        find("loading-late").textContent =
          "Taking longer than usual." +
          (session.stage === "playing" ? " Your run keeps going without you." : "");
      }
      set(run.dungeon);
      // A figure that is not known yet is left out.
      const [left, owed, gate] = [session.secondsLeft(), session.debt(), session.gateOpensIn()];
      const others = seated(run).length;
      const parts: (Part | undefined)[] =
        mode === "down"
          ? [
              [coins(run.purse), "purse", "held"],
              gate > 0 ? [clock(gate), "to the gate"] : undefined,
              others > 1 ? [String(others), "debtors"] : undefined,
            ]
          : [
              left > 0 ? [clock(left), "left"] : undefined,
              session.player ? [coins(session.carried()), "HELLER", "held"] : undefined,
              owed > 0n ? [coins(owed), "owed", "debt"] : undefined,
            ];
      const known = parts.filter((part) => part !== undefined);
      const line = known.map((part) => part.join(" ")).join("|");
      if (line === shown) return;
      shown = line;
      state.replaceChildren(
        ...known.map(([figure, word, mark]) => {
          const part = document.createElement("span");
          const strong = document.createElement("b");
          strong.textContent = figure;
          if (mark) part.className = mark;
          part.append(strong, ` ${word}`);
          return part;
        }),
      );
    },
  };
}
