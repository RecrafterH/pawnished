import { owing } from "./chain/contracts";
import { explorer, explorerTx } from "./chain/endpoints";
import { asks, deedsFor, JOB_NAMES, refundCap } from "./chain/errand";
import { GEAR, wearsDown, type Slot } from "./chain/gear";
import { coins } from "./chain/heller";
import { DUNGEONS, seatsOf } from "./chain/lobbies";
import { GOODS, aPiece, pieces } from "./chain/market";
import { PURSE, wantedIn, type Offer, type Session } from "./chain/session";
import { botName, SEAT_COLOURS } from "./game/seats";
import { askToSignIn } from "./account";
import { canSignIn } from "./signin";
import type { Station, Town } from "./game/town";
import { DEBTORS } from "./heroes";
import { card, post, tell, type Receipt, type Story } from "./story";
import { TOWN_WARE_PRICES, WARE_LIMITS, WARES, type Stock } from "./wares";
import {
  H_E_L_L_E_R as HELLER,
  LIQUIDATION_PERCENT,
  Dungeon,
  H_E_A_R_T as HEART,
  BLADE_PRICE,
  Gear,
  HASTE_SLOTS,
  KEPT_ON_DEATH_PERCENT,
  LASH_PRICE,
  LOAN_FEE_PERCENT,
  Hero,
  LOBBY_SECONDS,
  Phase,
  FAUCET_FLOOR,
  FAUCET_HELLER,
  Potion,
  POTION_HEAL,
  RoomSize,
  MASTER_WARNING_TICKS,
  SLOTS_PER_SECOND,
  STRENGTH_SLOTS,
  TICK_SLOTS,
  TILT_PERCENT,
  TOLL_CAP_PERCENT,
  TOWN_POTION_PRICE,
  Job,
  type PlayerState,
} from "./generated";
import { Refused } from "./chain/errors";
import { soundFile } from "./sound";
import { TOUCHED } from "./touch";

/** Set once the player has walked out of a run. Brewing is kept from them until then. */
const ESCAPED_KEY = "pawnished.escaped";
/** The most a run has brought home over its purse, in this browser. */
const BEST_KEY = "pawnished.best";

/**
 * The stations of the town that open a page: the button of the bar that does
 * it, what the square says there, and the word on the button a touched
 * screen shows for it in place of E.
 */
const PAGES: Partial<Record<Station, { button: string; says: string; act: string }>> = {
  exchange: {
    button: "exchange-open",
    says: "Open the Pawn Exchange. Tickets change hands here.",
    act: "Open the Exchange",
  },
  debtors: {
    button: "cast-open",
    says: "Look over the debtors and choose yours.",
    act: "Choose a debtor",
  },
};
/** A station's line as the square says it: led by its key where there is a keyboard. */
const said = (line?: string) => (!line ? "" : TOUCHED ? line : `E · ${line}`);
/** How long the Usurer's seal stays on a slip that was signed for, if no loan comes of it. */
const SEAL_MS = 1500;
/** Kept once the square's keys have been learned, so that they are not said again. */
const KEYS_KEY = "pawnished.keys";
/** Kept once a run has gone down with an arm, so that what it costs the arm is not said again. */
const ARM_WARNED_KEY = "pawnished.armWarned";
/** Where it is kept that this browser was told how a Safeback's shell works. */
const SHELL_KEY = "pawnished.shell";
/** How long news of the dungeon stays on screen, in seconds. */
const NEWS_SECONDS = 8;
/** How long before the gate opens a first run is told that the Usurer lends, in seconds. */
const LOAN_HINT_AT = 45;
/** How long before time is up, and before the gate shuts for good, the hero is warned. */
const WARNING_SECONDS = 10;
/** What there is to know about each wave of the hounds, the first wave first. */
const HOUND_NEWS = [
  "His hounds are out. These can still be killed.",
  "More hounds, and these run faster.",
  "The last pack. No blow hurts them: run.",
];
/** How long a rival's sale is news. */
const SALE_SECONDS = 4;
/** A price counts as high in the top fifth of its band, in percent of the band. */
const HIGH_PRICE_PERCENT = 80n;
/** A tide that turns by this much of its band is news, in percent. */
const TURN_NEWS_PERCENT = 30n;
/** After a turn of the market was news, no other is for this long. */
const MARKET_QUIET_SECONDS = 25;
/**
 * How long a line of news is up before it fades, and how long the same
 * kind of line keeps quiet after. The market's lines share one quiet.
 */
const LINE_MS = 4_500;
const LINE_QUIET_MS = 20_000;
/** From what a pouch is worth the Merchant is worth the walk. */
const WORTH_THE_WALK = 5n * HELLER;

/** A dungeon's master is heard this long before he wakes. */
const MASTER_WARNING_SECONDS = Number(
  (BigInt(MASTER_WARNING_TICKS) * TICK_SLOTS) / SLOTS_PER_SECOND,
);
/** Who makes off with a hero's coins in each dungeon. */
const THIEVES: Record<Dungeon, string> = {
  [Dungeon.OldMint]: "a Pinchbat",
  [Dungeon.Blackwood]: "a Will-o'-wisp",
  [Dungeon.Hoard]: "an Armoured Imp",
};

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
const ROOMS: [RoomSize, string, string][] = [
  [RoomSize.Solo, "Alone", "Monsters only · 3 minutes"],
  [RoomSize.Duel, "Duel", "2 debtors · 3 minutes"],
  [RoomSize.Squad, "Squad", "4 debtors · 5 minutes"],
  [RoomSize.Full, "Full room", "8 debtors · 5 minutes"],
];

/**
 * What the run setup says of each dungeon: who lives there, what is special
 * about it, its master's portrait and how many skulls of three it is given.
 */
const WAYS: Record<Dungeon, { meets: string; twist: string; boss: string; skulls: number }> = {
  [Dungeon.OldMint]: {
    meets: "Gilded Slimes, Pinchbats, Safebacks",
    twist: "The plain way down. A Pinchbat steals your coin.",
    boss: "mintmaster",
    skulls: 1,
  },
  [Dungeon.Blackwood]: {
    meets: "Thornlings, Werewolves, Will-o'-wisps",
    twist: "The moon rises, and the Werewolves go mad under it.",
    boss: "alpha",
    skulls: 2,
  },
  [Dungeon.Hoard]: {
    meets: "Wyrmlings, Armoured Imps, Gold Golems",
    twist: "Lava and molten gold, and a gate that moves.",
    boss: "dragon",
    skulls: 3,
  },
};

export const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** A new element with its text and its class. */
export function tag<K extends keyof HTMLElementTagNameMap>(name: K, text = "", className = "") {
  const made = document.createElement(name);
  [made.textContent, made.className] = [text, className];
  return made;
}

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
 * HELLER at a glance, for the purse on the HUD: tenths at most, rounded as
 * the Tollkeeper rounds, so that both say the same. The exact sum is on the
 * receipt at the end of a run.
 */
const glance = (units: bigint) => String(Math.round((Number(units) * 10) / Number(HELLER)) / 10);

/**
 * HELLER in a figure that moves while it is read, like a falling toll or a
 * growing debt: always one decimal, so the line keeps its length and only
 * its last digit turns.
 */
const running = (units: bigint) => (Number(units) / Number(HELLER)).toFixed(1);

/**
 * Said while a wallet's own window is open. A fixed supply means nobody can
 * register the token's name any more, so the wallet does not know it.
 */
const CONFIRM = "Confirm in your wallet\nIt lists HELLER as an unknown token: that is the purse.";

/** A slot of the bar that is clicked or tapped stands for its key, for a screen without one. */
const press = (key: string) =>
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));

/** Minutes and seconds, as on the clock. */
export const clock = (seconds: number) => {
  const whole = Math.ceil(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
};

/** What is said of a room that never got down. A run that did is told as a story. */
function calledOff(session: Session): string {
  const { broughtHome: home, run } = session;
  const never = home !== undefined && run?.endsAtSlot === 0n;
  return never ? "The room never got down. Your purse is back in your wallet." : "";
}

/**
 * What the goods the hero carried would have fetched from the Merchant when
 * they were last seen alive below. Kept here because the prices go with the
 * run. Goods nobody sold are lost with a hero who falls.
 */
let lostBelow = 0n;

/**
 * The last run's sums, line by line, as the program settled them: from the
 * purse staked, every HELLER that came in or went out, down to what came
 * home. The lines add up to it for every ending, and a line of nothing is
 * left out. What the Usurer and the gate were owed is taken only as far as
 * there was anything left to take it from, as the program does.
 */
function settlement(session: Session): [string, string][] {
  const { broughtHome: home, paid, owedBelow, run, player, cut, standings } = session;
  if (home === undefined || !run || !player) return [];
  const lines: [string, string][] = [["Purse staked", coins(run.purse)]];
  // Called off before it began: the purse came back whole.
  if (run.endsAtSlot === 0n) return lines;
  let left = run.purse;
  const add = (name: string, sum: bigint) => {
    if (sum === 0n) return;
    left += sum;
    lines.push([name, sum > 0n ? `+${coins(sum)}` : `−${coins(-sum)}`]);
  };
  const take = (name: string, sum: bigint) => {
    const there = left > 0n ? left : 0n;
    add(name, -(sum < there ? sum : there));
  };
  const { name } = DEBTORS[player.hero];
  const fee = (player.borrowed * LOAN_FEE_PERCENT) / 100n;
  add("Made below", player.heller - player.gateSale);
  add("Sold at the gate", player.gateSale);
  add(`Borrowed, less his ${LOAN_FEE_PERCENT}% fee`, player.borrowed - fee);
  add("Wares bought", -player.spent);
  add("Coins thrown at him", -player.thrown);
  add("Bounties placed", -player.pledged);
  add(`Taken by ${THIEVES[run.dungeon]}`, -session.stolen());
  add("The Usurer collected", -session.collected());
  add("His imps' fees", -session.fees());
  if (paid) {
    take("Loan repaid, with interest", paid.loan);
    take("Owed for the arm's blows", paid.arms);
    take("Toll at the gate", paid.toll);
    // An errand kept gives part of that toll back, before he takes his cut.
    add("Errand kept, toll back", session.errandBack ?? 0n);
  } else {
    take("Loan repaid, with interest", owedBelow ?? 0n);
    // Whoever does not walk out keeps a share of the purse at most: the rest stays below.
    const share = (run.purse * KEPT_ON_DEATH_PERCENT) / 100n;
    if (left > share) add("Left below when you fell", share - left);
    take("Bounty on whoever struck you down", player.revenge);
  }
  if (cut) add(`His cut, toward ${name}'s debt`, -cut);
  if (left !== home) console.warn("The settlement does not add up", { left, home });
  const standing = standings?.[player.hero];
  if (cut && standing && owing(standing) === 0n) lines.push([`${name}'s contract`, "Redeemed"]);
  return lines;
}

/** How long the story of a run is up before a key can put it away, in milliseconds. */
const STORY_HOLD_MS = 800;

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
 * How everyone in a room for more came out of it: whoever walked out first,
 * by what they carried, then the rest. Under it, who owed him the most.
 */
function roomRanking(session: Session): HTMLElement[] {
  const everyone = session.player ? [session.player, ...session.rivals()] : [];
  if (everyone.length < 2) return [];
  const out = (player: PlayerState) => player.leftAtSlot > 0n;
  const carried = (player: PlayerState) => (out(player) ? player.heller : -1n);
  const rows = everyone
    .sort((a, b) => Number(carried(b) - carried(a)))
    .map((player) => {
      const row = tag("li", "", player.seat === session.player?.seat ? "me" : "");
      const fate = out(player) ? "ESCAPED" : session.healthOf(player) === 0 ? "FELL" : "LOCKED IN";
      row.append(
        tag("b", session.nameOf(player)),
        tag("span", fate, out(player) ? "out" : "lost"),
        tag("i", out(player) ? `${coins(player.heller)} carried` : ""),
      );
      return row;
    });
  // The bots are named under the players: they take nothing home either way.
  for (const { seat, fell } of session.bots()) {
    const row = tag("li", "", "bot");
    row.append(
      tag("b", botName(seat)),
      tag("span", fell ? "FELL" : "STAYED BELOW"),
      tag("i", "BOT"),
    );
    rows.push(row);
  }
  const deepest = everyone.reduce((most, player) =>
    player.borrowed > most.borrowed ? player : most,
  );
  if (deepest.borrowed > 0n) {
    const owed = `Deepest in debt: ${session.nameOf(deepest)}, ${coins(deepest.borrowed)} borrowed`;
    rows.push(tag("li", owed, "award"));
  }
  return rows;
}

/** How long the letter lies open by itself when its errand arrives. */
const LETTER_MS = 6_000;
/** How long it takes to shrink into its slot. */
const LETTER_AWAY_MS = 300;
/** How long the bar says that the errand's deed is done. */
const DEED_NEWS_MS = 6_000;
/** A beat before the stamp comes down on the slip, and how long its four frames take. */
const [STAMP_WAIT_MS, STAMP_MS] = [900, 240];

/** The run whose errand has had its stamp. */
let stamped = "";

/**
 * The slip of the run's errand on the results: who it was for, what it
 * asked, and the stamp the payout gave it. An errand that was never opened
 * keeps his seal whole and gets no stamp.
 */
function slip(session: Session): void {
  const box = element("story-errand");
  const { errand, run, errandBack: back } = session;
  box.hidden = !errand || !run;
  if (!errand || !run) return;
  const [name, line, stamp] = [...box.querySelector(".slip")!.children] as HTMLElement[];
  const [asked, free] = [box.querySelector(".slip + p")!, box.querySelector("small")!];
  const counted = errand.job !== undefined && back !== undefined;
  const kept = counted && back > 0n;
  name.textContent = counted ? JOB_NAMES[errand.job!] : "Never opened";
  // The slip is narrow: it carries what came of it, and what was asked stands under it.
  line.textContent = kept
    ? `Toll back +${coins(back)}`
    : counted
      ? "Left undone"
      : "His seal is whole";
  asked.textContent = counted ? asks(errand.job!, run) : "It was not read in time.";
  // Only an errand that was read and left is told that it costs nothing.
  free.hidden = !counted || kept;
  stamp.className = counted ? (kept ? "kept" : "broken") : "unread";
  // The stamp comes down once a run: a story told again finds it landed.
  if (!counted || stamped === session.address) return;
  stamped = session.address ?? "";
  // The stamp comes down a beat after the slip is seen, with its sound on the third frame.
  stamp.classList.add("waiting");
  setTimeout(() => {
    stamp.classList.remove("waiting");
    stamp.classList.add("landing");
    setTimeout(() => {
      chime("award_stamp");
    }, 120);
    setTimeout(() => stamp.classList.remove("landing"), STAMP_MS);
  }, STAMP_WAIT_MS);
}

/**
 * Returns what lays the last run over the square as the Usurer tells it,
 * with the receipt under it, until the player puts it away. It answers
 * whether the run has a story at all.
 */
function storyCard(session: Session, again: () => (() => void) | undefined): () => boolean {
  const [page, headline, title, lines, receipt] = [
    element("story"),
    element("story-headline"),
    element("story-title"),
    element("story-lines"),
    element("story-receipt"),
  ];
  const [home, net] = [element("story-home"), element("story-net")];
  const face = element<HTMLImageElement>("story-face");
  const link = element<HTMLAnchorElement>("story-link");
  let told: Story | undefined;
  let toldOf = "";
  /** The run whose sum was last held against the best so far, and what came of it. */
  let [weighed, best] = ["", ""];
  // Put away, it stays away until there is another run to tell.
  let read = false;
  /** When the run that is being carried home was seen to end. */
  let endedAt = 0;
  /**
   * The story before its sums are known. A run takes a few seconds to be
   * written to Solana: its end is told at once, and the sums follow.
   */
  const early = (): boolean => {
    const { run, player } = session;
    if (session.stage !== "leaving" || !run || !player || run.endsAtSlot === 0n) {
      endedAt = 0;
      return false;
    }
    endedAt ||= performance.now();
    // The banner over the dungeon has its moment first.
    if (performance.now() - endedAt < ENDING_MS) return false;
    const out = player.leftAtSlot > 0n;
    const fate = out ? "Escaped" : session.health() === 0 ? "You fell" : "The gate shut";
    page.classList.add("pending");
    page.hidden = false;
    toldOf = "";
    write(headline, fate);
    headline.style.color = out ? "var(--verdigris)" : "var(--ember)";
    // The sum is known before Solana has it, by the rules the payout goes by.
    const sum = out ? session.leftWith() : session.keptBelow();
    page.classList.toggle("unsummed", sum === undefined);
    if (sum !== undefined) figure(sum, run.purse);
    write(element("story-pending"), session.note || "Being written to Solana…");
    return true;
  };
  /** The sum that reaches the wallet, and how it stands against the purse. */
  const figure = (sum: bigint, purse: bigint) => {
    // Until the payout is on Solana the sum is the page's own reckoning, and says so.
    const known = session.stage === "over" && !session.paysLater;
    write(home, `${known ? "" : "≈ "}${coins(sum)}`);
    const won = sum - purse;
    write(net, won < 0n ? `▼ ${coins(-won)}` : `▲ ${coins(won)}`);
    net.className = won < 0n ? "falling" : "rising";
  };
  const shut = () => {
    read = page.hidden = true;
  };
  const done = element("story-done");
  // A guest is told where their winnings are kept, and can sign in for the next run.
  const guest = element("story-guest");
  guest.querySelector("button")!.addEventListener("click", () => {
    shut();
    askToSignIn();
  });
  element("story-shut").addEventListener("click", shut);
  done.addEventListener("click", shut);
  // Straight down again, into a room like the last, if this page knows of one.
  const rerun = element("story-again");
  rerun.addEventListener("click", () => {
    shut();
    again()?.();
  });
  // A key still being hammered from the run must not put the story away unread.
  let shownAt = 0;
  takeKeys(page, (key) => {
    // Nor is it put away before Solana has the run.
    const settled = told && session.stage === "over" && performance.now() - shownAt > STORY_HOLD_MS;
    if (settled && (key === "Escape" || key === "Enter")) shut();
  });
  element("story-post").addEventListener("click", () => {
    if (!told) return;
    const text = encodeURIComponent(post(told));
    window.open(`https://x.com/intent/post?text=${text}`, "_blank", "noopener");
  });
  element("story-card").addEventListener("click", async () => {
    if (!told) return;
    const save = document.createElement("a");
    try {
      [save.href, save.download] = [await card(told, session.name()), "pawnished-run.png"];
      save.click();
    } catch (error) {
      console.warn("no card of this run:", error);
    }
  });
  return () => {
    const writing = session.stage === "leaving";
    const bill = writing || session.stage === "over" ? receiptOf(session) : undefined;
    if (!bill) {
      told = undefined;
      read = false;
      if (early()) return true;
      page.classList.remove("pending", "unsummed", "writing");
      page.hidden = true;
      return false;
    }
    if (read) return true;
    if (writing) {
      // The banner over the dungeon has its moment first.
      endedAt ||= performance.now();
      if (performance.now() - endedAt < ENDING_MS) return false;
    }
    if (page.hidden || page.classList.contains("pending")) {
      page.classList.remove("pending", "unsummed");
      page.hidden = false;
      shownAt = performance.now();
    }
    // The card is whole at once. Only the way on waits until Solana has the run.
    page.classList.toggle("writing", writing);
    for (const button of [done, rerun, element("story-shut")] as HTMLButtonElement[]) {
      button.disabled = writing;
    }
    // Told at the end with the sums the run ended with, and again with the
    // payout's, which have the last word. Its pawn ticket is written out a
    // moment after them, and the story is told again with that too.
    const of = [
      session.address,
      bill.trophy,
      bill.home,
      bill.collected,
      session.cut,
      session.errandBack,
      session.stage,
      session.paysLater,
      session.payout,
    ].join(" ");
    if (toldOf !== of || !told) {
      [told, toldOf] = [tell(bill), of];
      write(headline, told.headline);
      headline.style.color = told.colour;
      // He does not like to see a debtor walk out.
      const mood = bill.ending === "out" ? "annoyed_" : "";
      face.src = `/assets/portraits/usurer_${mood}128.png`;
      write(title, told.title);
      lines.replaceChildren(
        ...told.lines.map((line) => {
          const row = document.createElement("p");
          row.textContent = line;
          return row;
        }),
      );
      element("story-room").replaceChildren(...roomRanking(session));
      rerun.hidden = !again();
      // With a way straight down again, the way back is the quieter of the two.
      done.classList.toggle("quiet", !rerun.hidden);
      guest.hidden = !canSignIn || session.connected() !== undefined;
      slip(session);
      receipt.replaceChildren(
        ...settlement(session).flatMap(([about, sum]) => [
          Object.assign(document.createElement("dt"), { textContent: about }),
          Object.assign(document.createElement("dd"), { textContent: sum }),
        ]),
      );
      // Up or down against the purse the run began with.
      figure(bill.home, bill.purse);
      // The goods nobody sold never came up, so they are told under the
      // total and not among the lines that add up to it.
      const lost = !session.paid && lostBelow > 0n;
      write(element("story-lost"), lost ? `Goods left below, worth ≈ ${coins(lostBelow)}` : "");
      const won = bill.home - bill.purse;
      const signed = (sum: bigint) => (sum < 0n ? `▼ ${coins(-sum)}` : `▲ ${coins(sum)}`);
      // Held against the best once, by the payout's sums: the story is told
      // again when they and the ticket come. Until then nothing is said of it.
      if (weighed !== session.address) best = "";
      if (weighed !== session.address && session.stage === "over") {
        weighed = session.address ?? "";
        const kept = localStorage.getItem(BEST_KEY);
        const before = kept !== null && /^-?\d+$/.test(kept) ? BigInt(kept) : undefined;
        if (before === undefined || won > before) localStorage.setItem(BEST_KEY, String(won));
        const beaten = before !== undefined && won > before && won > 0n;
        best = beaten
          ? "Your best run yet."
          : before === undefined || before <= 0n
            ? ""
            : `Your best run so far: ${signed(before)}`;
      }
      write(element("story-best"), best);
    }
    // One line for the chain: what is being written, or how much of the
    // run it holds and where to look.
    const moves = session.player?.lastAction ?? 0;
    // The run's own accounts are closed once it is paid out: the transaction
    // that paid it out is where it shows, and the link waits for it.
    const { payout } = session;
    link.hidden = writing || !payout;
    if (payout && !link.href.includes(payout)) link.href = explorerTx(payout);
    const then = link.hidden ? "" : " · ";
    write(
      element("story-moves"),
      writing
        ? session.note || "Writing the run to Solana…"
        : session.paysLater
          ? "Paid out to your wallet once his errand is back, within 20 minutes"
          : moves > 0
            ? `${moves} moves played on MagicBlock, settled on Solana · none asked you to sign${then}`
            : `Settled on Solana${then}`,
    );
    return true;
  };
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
    // What he holds, and what is still owed on it.
    const left = standing
      ? ` ${coins(owing(standing))} of ${coins(standing.debt)} HELLER still owed.`
      : "";
    write(
      owes,
      redeemed ? `Redeemed. ${heirloom.back}` : `${heirloom.name}, held by the Usurer.${left}`,
    );
    const share = standing?.debt ? Number((standing.repaid * 100n) / standing.debt) : 0;
    bar.style.width = `${share}%`;
  };
}

/**
 * Returns what draws the wardrobe on the debtor's card: what of the wallet's
 * pawn tickets they wear into the next run, and a pet. A click changes it.
 * It only shows for a wallet that holds something to wear, and not in a run.
 */
function wardrobe(session: Session): (open: boolean) => void {
  const [row, more, card] = [element("debtor-worn"), element("debtor-more"), element("debtor")];
  const empty = ["Nothing worn", "No pet", "No arm"];
  // The card stays small while the hero walks the square: what they wear is a click away.
  more.addEventListener("click", () => card.classList.toggle("open"));
  const slots = [...row.querySelectorAll("button")].map((button, i) => {
    const slot = i as Slot;
    button.addEventListener("click", () => session.change(slot));
    return {
      slot,
      button,
      picture: button.querySelector("img")!,
      label: button.querySelector("span")!,
      asks: button.title,
    };
  });
  return (open) => {
    let any = false;
    for (const { slot, button, picture, label, asks } of slots) {
      const { fits, wears } = session.wardrobe(slot);
      button.hidden = fits.length === 0;
      any ||= fits.length > 0;
      picture.hidden = !wears;
      if (!wears) {
        write(label, empty[slot]);
        button.title = asks;
        continue;
      }
      const { name, file, does, brief } = GEAR[wears.gear];
      const path = `/assets/tickets/${file}.png`;
      if (!picture.src.endsWith(path)) picture.src = path;
      // A run takes its share out of an arm at the door, drawn or not.
      const { arm } = GEAR[wears.gear];
      const runs = wears.charges && arm ? Math.ceil(wears.charges.left / arm.aRun) : 0;
      const left = !wears.charges
        ? ""
        : runs === 0
          ? " Spent: a keepsake now."
          : ` ${wearsDown(wears.gear)} Good for ${runs} more ${runs === 1 ? "run" : "runs"}.`;
      // The slot says it in a line; the whole of it is there to hover over.
      const lasts = !wears.charges
        ? ""
        : runs === 0
          ? " · Spent"
          : ` · ${runs} ${runs === 1 ? "run" : "runs"} left`;
      write(label, `${name} · ${brief}${lasts}`);
      button.title = `${name}. ${does}${left} Click to change.`;
    }
    more.hidden = !open || !any;
    row.hidden = more.hidden || !card.classList.contains("open");
    write(more, row.hidden ? "What they wear ▾" : "What they wear ▴");
  };
}

/** Who is at the door of the room the player waits at, and what happens next. */
function atTheDoor(session: Session): string {
  const { run } = session;
  if (!run) return "";
  const [here, seats] = [session.gathered(), seatsOf(run.room)];
  const opensIn = Number(run.openedAt + LOBBY_SECONDS) - Date.now() / 1000;
  const next = session.canStart()
    ? "go down when you like"
    : opensIn > 0
      ? `anyone can start in ${clock(opensIn)}`
      : "going down…";
  // A seat nobody takes is a bot's. A room for one has none to spare.
  const bots = seats > 1 && here < seats ? "Bots fill empty seats · " : "";
  const { name } = GOODS[wantedIn(run.runId)];
  const pays = name.endsWith("s") ? "pay" : "pays";
  const after = `${name[0].toUpperCase()}${name.slice(1)} ${pays} ${TILT_PERCENT}% more`;
  return `Waiting for players: ${here} of ${seats} · ${next}\n${bots}${after}`;
}

/** How far off, across and down, a master or a rival is still on the screen. */
const IN_SIGHT = { across: 10, down: 6 };

/**
 * A line under the screen: words, a sum with the coin before it, a key, or
 * words in a colour. A line is dimmed for what cannot be done yet, and has
 * an ember edge for what is aimed at the hero.
 */
type Bit =
  | string
  | { coin: bigint }
  | { key: string }
  | { colour: "violet" | "ember" | "mist"; text: string };
type Line = { bits: Bit[]; tone?: "dim" | "ember" | "armed" };

/** How long the price on the hero's own head is told under the screen, before it is only over it. */
const WARNED_MS = 4_000;

/** The price on the hero's own head, once it has risen. */
function onYourHead(bounty: bigint): Line {
  return {
    bits: [{ coin: bounty }, " on your head. Whoever strikes you down takes it."],
    tone: "ember",
  };
}

/** How long a bounty stays aimed, waiting for the second B. */
const AIMED_MS = 3_000;
/** What puts a bounty: the key, or on a touched screen the button. */
export const BOUNTY_KEY = TOUCHED ? "Bounty" : "B";
/** How long what became of a bounty is told. */
const PLEDGED_MS = 4_000;

/**
 * The one head the hero can put a bounty on now, if a rival is there: who it
 * hits, or why not yet. `seat` is set when B would aim it.
 */
function bountyHint(session: Session): { line: Line; seat?: number } | undefined {
  const target = session.bountyTarget();
  if (!target) return undefined;
  const { rival, avenges, why } = target;
  // A hero on their feet is only told of it with the rival on the screen.
  // The fallen name their slayer from wherever they lie.
  const { x, y } = session.hero;
  const inSight =
    Math.abs(rival.x - x) <= IN_SIGHT.across && Math.abs(rival.y - y) <= IN_SIGHT.down;
  if (!avenges && !inSight) return undefined;
  // The fallen can neither earn nor repay any more: what keeps them from it is no news to them.
  if (avenges && why) return undefined;
  const key = { key: BOUNTY_KEY };
  const sum = { coin: session.bounty() };
  // The program counts the loan, not what is still owed on it: one loan rules them out for the run.
  if (why === "owing") {
    const usurer = { colour: "violet", text: "the Usurer" } as const;
    return { line: { bits: [key, "No bounties after a loan from ", usurer], tone: "dim" } };
  }
  if (why === "short") {
    const carried = ` · you carry ${coins(session.carried())}`;
    return { line: { bits: [key, "A bounty costs ", sum, carried], tone: "dim" } };
  }
  const put = [key, "Put ", sum, ` on ${session.nameOf(rival)}'s head`];
  if (!avenges) return { line: { bits: put }, seat: rival.seat };
  const slain = { colour: "ember", text: "they struck you down" } as const;
  return { line: { bits: [...put, " · ", slain], tone: "ember" }, seat: rival.seat };
}

/** What the second B is waiting for: the head it was aimed at stays the one it goes on. */
function aimedLine(session: Session, rival: PlayerState): Line {
  const again = { colour: "ember", text: `${BOUNTY_KEY} again` } as const;
  const head = ` on ${session.nameOf(rival)}'s head`;
  const bits: Bit[] = [{ key: BOUNTY_KEY }, again, ": put ", { coin: session.bounty() }, head];
  // A finger has no Esc: there the bounty is let go by waiting.
  if (!TOUCHED) bits.push(" · ", { colour: "mist", text: "Esc cancels" });
  return { bits, tone: "armed" };
}

/** What is said under the screen to a hero who is out, and whether the others play on. */
function watching(session: Session): string {
  const how = session.player?.leftAtSlot
    ? "You are out"
    : session.slain()
      ? "A rival struck you down"
      : "You fell";
  const others = session.rivals().some((rival) => session.isInside(rival));
  return others ? `${how}. The others play on.` : `${how}.`;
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

/** What a hero takes home, held against the purse they staked. */
const against = (home: bigint, purse: bigint) =>
  home === purse
    ? "your purse, no more and no less"
    : home < purse
      ? `▼ ${running(purse - home)} under your purse`
      : `▲ ${running(home - purse)} over your purse`;

/** What the Tollkeeper says to a hero in front of the gate. */
function tollkeeper(session: Session): string {
  const opensIn = session.gateOpensIn();
  if (opensIn > 0) return `The gate opens in ${clock(opensIn)}.`;
  const out = session.wayOut();
  if (!out) return "";
  const usurer = out.debt > 0n ? ` The Usurer takes his ${running(out.debt)}.` : "";
  const dust = out.loot > 0n ? ` I give you ${running(out.loot)} for what you carry.` : "";
  // Only a debt can keep a hero in: the toll never takes all they made.
  if (out.home < 0n) {
    const short = ` You are ${running(-out.home)} short of it. Earn it down here, or the gate stays shut.`;
    return `${dust}${usurer}${short}`.trim();
  }
  // What it is made of is on the receipt afterwards. Here it is one offer.
  const home = out.home - out.cut;
  const purse = against(home, session.run!.purse);
  if (out.toll === 0n) {
    return `You made nothing down here, so I take nothing.${dust} Leave with ${running(home)}: ${purse}.`;
  }
  if (out.toll < out.asked) {
    const later = session.overtimeLeft() === undefined ? " Wait, and I take less." : "";
    return `My toll is ${running(out.asked)}, but I take no more than ${TOLL_CAP_PERCENT}% of what you made: ${running(out.toll)}. Leave with ${running(home)}: ${purse}.${later}`;
  }
  const moves = session.overtimeLeft() === undefined ? "falls" : "climbs";
  return `Pay ${running(out.toll)} and leave with ${running(home)}: ${purse}. The toll ${moves} while you wait.`;
}

/** What the Merchant says to a hero at his stall. */
function merchant(session: Session): string {
  const paid = session.bidForAll();
  if (paid === 0n) return "Bring me dust, plate or feathers and I will pay you for them.";
  // The Tollkeeper buys it too, for less: said here, where there is still a choice.
  const gate = session.gateBid();
  const there = gate > 0n ? ` The gate gives ${running(gate)}.` : "";
  return `I pay ${running(paid)} HELLER for all you carry.${there}`;
}

/** One good as the bar and the Merchant's counter show it. */
type Shown = (typeof GOODS)[number] & {
  chip: HTMLElement;
  /** In the bar: how much of it the hero carries, and what a piece fetches. */
  held: HTMLElement;
  price: HTMLElement;
  /** On the counter: what he pays for a piece, what is carried, and the button that sells it. */
  quote: HTMLElement;
  carried: HTMLElement;
  sell: HTMLButtonElement;
};

/** Builds a chip in the bar and a row on the Merchant's counter for every good. */
function goodsShown(session: Session): Shown[] {
  const [bar, counter] = [element("goods"), element("offers")];
  return GOODS.map((entry) => {
    const icon = () => {
      const picture = tag("i");
      picture.style.backgroundImage = `url("/assets/icons/${entry.icon}.png")`;
      return picture;
    };
    const [held, price] = [tag("strong"), tag("b")];
    const chip = tag("span", "", "good");
    chip.append(icon(), held, price);
    // Its frame lights for a moment whenever what is carried of it changes.
    chip.addEventListener("animationend", () => chip.classList.remove("changed"));
    bar.append(chip);

    const [quote, carried, sell] = [tag("b"), tag("span"), document.createElement("button")];
    sell.textContent = "Sell";
    sell.title = "A sale presses the price of what is sold down for a while, for everyone.";
    sell.addEventListener("click", () => session.sell(entry.good));
    const offer = tag("div", "", "offer");
    const name = tag("span", `${entry.name[0].toUpperCase()}${entry.name.slice(1)}`);
    offer.append(icon(), name, quote, carried, sell);
    counter.append(offer);
    return { ...entry, chip, held, price, quote, carried, sell };
  });
}

/**
 * Stands one thing on a counter: its name and number key over it, how many
 * are held, its picture, and a price tag hanging under it. What it does is
 * said under the counter while the pointer or the focus is on it.
 */
function onCounter(shelf: HTMLElement, key: number, name: string, file: string, does: string) {
  const says = shelf.nextElementSibling as HTMLElement;
  const button = tag("button", "", "ware");
  const icon = new Image();
  [icon.src, icon.alt] = [`/assets/${file}.png`, ""];
  // The pictures are drawn at half the size they stand at.
  icon.addEventListener("load", () => (icon.width = icon.naturalWidth * 2));
  const [held, price] = [tag("i"), tag("span", "", "tag")];
  button.append(tag("span", name), tag("b", String(key)), held, icon, price);
  const tell = () => write(says, `${name}. ${does}`);
  if (TOUCHED) {
    // A finger has nothing to hover with: its first tap tells what a thing
    // is, and only a second one on the same thing buys it.
    button.addEventListener("click", (event) => {
      if (says.dataset.told === name) return;
      says.dataset.told = name;
      tell();
      event.stopImmediatePropagation();
    });
  } else {
    for (const shown of ["pointerenter", "focus"]) button.addEventListener(shown, tell);
    for (const gone of ["pointerleave", "blur"])
      button.addEventListener(gone, () => write(says, ""));
  }
  shelf.append(button);
  return { button, held, price };
}

/**
 * Returns what draws the Merchant's wares: each on his counter with its
 * price and its number key, and on the belt what the hero carries.
 */
function shop(session: Session, open: () => boolean): () => void {
  const [shelf, belt] = [element("wares"), element("belt")];
  const stock = WARES.map(({ ware, name, file, does, key }, i) => {
    const stood = onCounter(shelf, i + 1, name, `wares/${file}`, does);
    stood.button.addEventListener("click", () => session.buy(ware));

    const carried = document.createElement("span");
    const [icon, count] = [new Image(), document.createElement("span")];
    [icon.src, icon.alt] = [`/assets/wares/${file}.png`, ""];
    carried.title = `${name}. ${does}`;
    carried.append(icon, count);
    belt.append(carried);
    return { ware, key, ...stood, carried, count };
  });
  document.addEventListener("keydown", ({ key, repeat }) => {
    const wanted = stock[Number(key) - 1];
    if (wanted && !repeat && open()) session.buy(wanted.ware);
  });
  return () => {
    for (const { ware, key, button, held, price, carried, count } of stock) {
      const has = session.carries(ware);
      write(price, coins(session.priceOf(ware)));
      write(held, `${has} of ${WARE_LIMITS[ware]}`);
      button.disabled = !session.canBuy(ware);
      carried.classList.toggle("none", has === 0);
      write(count, `${key ? `${key.toUpperCase()} ` : ""}×${has}`);
    }
  };
}

/**
 * Returns what draws the Merchant's shelf in town: a button for each potion
 * and ware, with its price, its number key and how many are in the bag.
 */
function townShop(session: Session, atStall: () => boolean): () => void {
  const [shelf, line] = [element("shelf"), element("stall-line")];
  const goods = [
    ...POTIONS.map(({ potion, name, bottle, does }) => ({
      good: { potion } as Stock,
      name: `Potion of ${name}`,
      file: `ui/${bottle}`,
      does,
      price: TOWN_POTION_PRICE,
      held: () => session.bag.potions[potion],
    })),
    ...WARES.map(({ ware, name, file, does }) => ({
      good: { ware } as Stock,
      name,
      file: `wares/${file}`,
      does,
      price: TOWN_WARE_PRICES[ware],
      held: () => session.bag.wares[ware],
    })),
  ];
  const stock = goods.map(({ good, name, file, does, price, held }, i) => {
    const stood = onCounter(shelf, i + 1, name, file, does);
    stood.price.textContent = coins(price);
    stood.button.addEventListener("click", () => void session.stockUp(good));
    return { good, button: stood.button, count: stood.held, held, price };
  });
  document.addEventListener("keydown", ({ key, repeat }) => {
    const wanted = stock[Number(key) - 1];
    if (wanted && !repeat && atStall()) void session.stockUp(wanted.good);
  });
  return () => {
    const worth = stock.reduce((sum, { held, price }) => sum + BigInt(held()) * price, 0n);
    write(
      line,
      worth > 0n
        ? `In your bag: ${coins(worth)} HELLER of wares.`
        : "Stock up before you go down. Whoever falls below loses what they brought.",
    );
    for (const { good, button, count, held } of stock) {
      button.disabled = !session.canStock(good);
      // How many are in the bag already, beside the key that buys one more.
      write(count, held() > 0 ? `×${held()}` : "");
    }
  };
}

/** Where something is from the hero, as on a compass. */
function compass(dx: number, dy: number): string {
  const [far, wide] = [Math.abs(dy) > 2 * Math.abs(dx), Math.abs(dx) > 2 * Math.abs(dy)];
  const [north, east] = [dy < 0 ? "north" : "south", dx > 0 ? "east" : "west"];
  return far ? north : wide ? east : `${north}-${east}`;
}

/** An arrow for each of the eight ways, clockwise from north. */
const ARROWS = "↑↗→↘↓↙←↖";

/**
 * Where the open gate lies from the hero, and what it costs to go through
 * right now: the words, and the sum apart from them, which alone is in the
 * colour of coins.
 */
function wayOut(session: Session): [words: string, sum: string] {
  // It falls until time is up, and climbs while the hounds are out.
  const toll = `${running(session.toll())} ${session.overtimeLeft() === undefined ? "▼" : "▲"}`;
  const { floor, hero } = session;
  if (!floor || session.atGate()) return ["toll", toll];
  const [dx, dy] = [floor.gate.x - hero.x, floor.gate.y - hero.y];
  const eighth = Math.round(Math.atan2(dx, -dy) / (Math.PI / 4));
  return [`Gate open ${ARROWS[(eighth + 8) % 8]} · toll`, toll];
}

/** The potions, with the key that brews each and the picture of its fragments. */
const POTIONS = [
  {
    potion: Potion.Healing,
    key: "f",
    name: "healing",
    icon: "icon_fragment_heal_14",
    bottle: "ware_potion_healing_24",
    does: `Heals ${POTION_HEAL / HEART} hearts.`,
  },
  {
    potion: Potion.Haste,
    key: "g",
    name: "haste",
    icon: "icon_fragment_haste_14",
    bottle: "ware_potion_haste_24",
    does: `Quicker steps for ${Number(HASTE_SLOTS) / Number(SLOTS_PER_SECOND)} seconds.`,
  },
  {
    potion: Potion.Strength,
    key: "h",
    name: "strength",
    icon: "icon_fragment_strength_14",
    bottle: "ware_potion_strength_24",
    does: `Harder blows for ${Number(STRENGTH_SLOTS) / Number(SLOTS_PER_SECOND)} seconds.`,
  },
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
  // How near a colour is to a potion is read off the fragment slot, not here.
  const bottles = bag.bottles[potion] > 0 ? ` ×${bag.bottles[potion]}` : "";
  return `${key.toUpperCase()}${bottles}`;
}

/** The icon of each arm on the item bar. */
const ARM_ICONS: Partial<Record<Gear, string>> = {
  [Gear.Crossbow]: "weapon_crossbow",
  [Gear.Pike]: "weapon_spear",
  [Gear.Lash]: "weapon_lash",
  [Gear.Blade]: "weapon_brimstone",
  [Gear.Hammer]: "weapon_hammer",
};

/** How long the word for how a run ended stands alone before the results come up under it. */
const ENDING_MS = 1200;
/** How long a banner stays over a run, in milliseconds. Its fading is in the stylesheet. */
const BANNER_MS = 1800;

const CRACK_MS = 1200;

/** The debt bar flashes for this long before a debt doubles. */
const CALL_WARNING_SECONDS = 10;

/**
 * A loan on a slip of the Usurer's contract: what comes into the hand, what
 * a kill pays with it, what is owed when the gate opens, and how near that
 * debt would be to the line at which he comes, in skulls. `carried` is what
 * the hero holds before signing.
 */
function offerSlip(offer: Offer, key: number, carried: bigint): HTMLButtonElement {
  const slip = document.createElement("button");
  const terms = document.createElement("dl");
  const term = (name: string, value: HTMLElement) => terms.append(tag("dt", name), value);
  term("You get", tag("dd", `${coins(offer.paid)} HELLER`));
  // Late in a run a kill may leave nothing, with or without his coin.
  const times = offer.drop > 0n ? Number((offer.dropWithLoan * 10n) / offer.drop) / 10 : 1;
  term("Kills pay", tag("dd", `×${times}`));
  term("Owed at the gate", tag("dd", `about ${running(offer.owedAtGate)}`));
  const share = (offer.owedAtGate * 100n) / (carried + offer.paid);
  const line = BigInt(LIQUIDATION_PERCENT);
  const skulls = tag("dd", "", "skulls");
  skulls.dataset.skulls = String(share >= line ? 3 : share * 4n >= line * 3n ? 2 : 1);
  skulls.title = `At the gate you would owe ${share}% of what you carry. He comes at ${line}%.`;
  term("Danger", skulls);
  slip.append(
    tag("b", String(key)),
    tag("strong", `Borrow ${coins(offer.amount)}`),
    terms,
    tag("small", TOUCHED ? "tap to sign" : `press ${key} to sign`),
    tag("i", "", "seal"),
  );
  return slip;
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
function showDebtors(session: Session, atStation: () => boolean): (hero: Hero) => void {
  const [name, calling] = [element("debtor-name"), element("debtor-calling")];
  const faces = [
    element<HTMLImageElement>("debtor-face"),
    element<HTMLImageElement>("account-face"),
  ];
  const [hearts, debt, weapon, says] = [
    element("debtor-hearts"),
    element("debtor-debt"),
    element("debtor-weapon"),
    element("debtor-says"),
  ];
  const skill = element("debtor-ability");
  // On a touched screen the card is folded to the face, which opens it.
  faces[0].addEventListener("click", () => element("debtor").classList.toggle("open"));
  const pick = (hero: Hero) => {
    const debtor = DEBTORS[hero];
    session.chosen = hero;
    localStorage.setItem(HERO_KEY, String(hero));
    write(name, debtor.name);
    write(calling, debtor.calling);
    for (const face of faces) face.src = `/assets/portraits/${debtor.sheet}_128.png`;
    showHearts(hearts, debtor.health, debtor.health);
    write(debt, debtor.debt);
    write(weapon, debtor.weapon);
    write(skill, `${debtor.ability.name} on ${TOUCHED ? "Ability" : "C"}: ${debtor.ability.does}`);
    write(says, `“${debtor.says}”`);
  };
  const cast = Object.keys(DEBTORS).length;
  const turn = (by: number) => {
    if (session.canChoose()) pick((session.chosen + by + cast) % cast);
  };
  element("before").addEventListener("click", () => turn(-1));
  element("after").addEventListener("click", () => turn(1));
  // At a station E opens it, so there the keys leave the debtor be. The arrows always turn.
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (repeat || atStation()) return;
    if (key.toLowerCase() === "q") turn(-1);
    if (key.toLowerCase() === "e") turn(1);
  });
  const kept = Number(localStorage.getItem(HERO_KEY));
  pick(kept in DEBTORS ? kept : Hero.Garrick);
  return pick;
}

/** Plays a short sound of the page's own, over the game. A browser that holds it back is no fault. */
function chime(key: string): void {
  const sound = new Audio(soundFile(key));
  sound.volume = 0.6;
  void sound.play().catch(() => {});
}

/** Sets a line only when it changed, so the page is not laid out every frame. */
function say(target: HTMLElement, { bits, tone }: Line): void {
  const said = JSON.stringify({ bits, tone }, (_, value) =>
    typeof value === "bigint" ? `${value}` : value,
  );
  if (target.dataset.said === said) return;
  target.dataset.said = said;
  const piece = (name: string, text: string, kind = "") =>
    Object.assign(document.createElement(name), { textContent: text, className: kind });
  target.replaceChildren(
    ...bits.map((bit) => {
      if (typeof bit === "string") return bit;
      if ("coin" in bit) return piece("b", coins(bit.coin));
      if ("key" in bit) return piece("kbd", bit.key);
      return piece("span", bit.text, bit.colour);
    }),
  );
  target.classList.toggle("dim", tone === "dim");
  target.classList.toggle("ember", tone === "ember" || tone === "armed");
  target.classList.toggle("armed", tone === "armed");
  target.classList.toggle("waiting", target.textContent!.endsWith("…"));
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
export function showHud(session: Session, town: Town, onEnter: () => void): (hero: Hero) => void {
  const [hud, square, door] = [element("hud"), element("town"), element("door")];
  const [descend, ledger, stall] = [element("descend"), element("ledger"), element("stall")];
  const [before, after, act] = [element("before"), element("after"), element("act")];
  const [start, invite] = [element("start"), element("invite")];
  const roster = element("roster");
  let listed = "";
  const purseOnSquare = element("held");
  const purseSum = purseOnSquare.querySelector("span")!;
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
  const showStory = storyCard(session, () => {
    const room = lastRoom;
    return room === undefined ? undefined : () => enter(room);
  });
  // The keys of the square are said until both have been used once.
  const keys = element("keys");
  const used = new Set<string>();
  keys.hidden = localStorage.getItem(KEYS_KEY) !== null;
  const learn = ({ key }: KeyboardEvent) => {
    const pressed = key.toLowerCase();
    if ("wasd".includes(pressed) || pressed.startsWith("arrow")) used.add("walk");
    if (pressed === "q" || pressed === "e") used.add("pick");
    if (used.size < 2) return;
    keys.hidden = true;
    localStorage.setItem(KEYS_KEY, "1");
    removeEventListener("keydown", learn);
  };
  if (!keys.hidden) addEventListener("keydown", learn);
  const showWardrobe = wardrobe(session);
  const ticketLink = element<HTMLAnchorElement>("ticket-link");
  // The find is told once: put away, it is in the Pawn Book and on the Exchange.
  element("ticket-shut").onclick = () => (session.ticket = undefined);
  const ticketPicture = element<HTMLImageElement>("ticket-picture");
  const [ticketName, ticketDoes] = [element("ticket-name"), element("ticket-does")];
  const paidOff = element("paid-off").firstElementChild as HTMLElement;
  const repayments = REPAYMENTS.map((whole) => {
    const amount = whole === undefined ? undefined : whole * HELLER;
    const button = tag("button", whole === undefined ? "Pay it all" : `Pay ${whole}`, "stack");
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
  /**
   * Each stall window, with what E says while it is shut. A window the
   * player shuts stays shut until they step off its spot or ask with E, and
   * its keys do nothing meanwhile: E only opens it again, and never pays,
   * sells or walks out at the same time.
   */
  const talks = new Map<HTMLElement, string>([
    [stall, "Talk to the Merchant"],
    [ledger, "Talk to the Usurer"],
    [descend, "Set up the run"],
    [pact, "Talk to the Usurer"],
    [trade, "Talk to the Merchant"],
    [exit, "Talk to the Tollkeeper"],
  ]);
  // A bounty aimed by the first B and waiting for the second, and what became of the last one.
  let aimed: { seat: number; until: number } | undefined;
  let pledged: { line: Line; until: number } | undefined;
  /** The seat the first B would aim at, as the hint last showed it. */
  let aimable: number | undefined;
  const [near, shut] = [new Set<HTMLElement>(), new Set<HTMLElement>()];
  /** Shows a window while the hero stands at it, unless the player shut it there. */
  const present = (panel: HTMLElement, at: boolean): boolean => {
    if (at) near.add(panel);
    else {
      near.delete(panel);
      shut.delete(panel);
    }
    panel.hidden = !at || shut.has(panel);
    return !panel.hidden;
  };
  // The choice of a room is not taken back while it is being opened.
  const close = (panel: HTMLElement) => {
    if (panel === descend && opening) return;
    shut.add(panel);
    panel.hidden = true;
  };
  /** The window the hero stands at with it shut, if any. */
  const asking = () => [...near].find((panel) => shut.has(panel));
  const reopen = (): boolean => {
    const panel = asking();
    if (!panel) return false;
    shut.delete(panel);
    panel.hidden = false;
    return true;
  };
  for (const panel of talks.keys()) {
    panel.querySelector(".shut")!.addEventListener("click", () => close(panel));
  }
  // Esc and a click on the world shut the window that is open.
  const closeOpen = () => {
    const open = [...near].find((panel) => !panel.hidden);
    if (open) close(open);
  };
  element("game").addEventListener("pointerdown", closeOpen);
  document.addEventListener(
    "keydown",
    (event) => {
      if (event.repeat) return;
      // Esc calls off an aimed bounty first, and only then shuts a window.
      if (event.key === "Escape") {
        if (aimed) aimed = undefined;
        else closeOpen();
      }
      if (event.key.toLowerCase() === "e" && reopen()) event.stopImmediatePropagation();
    },
    true,
  );
  const showShop = shop(session, () => !trade.hidden);
  const goods = goodsShown(session);
  const [way, patience] = [element("way"), element("patience").firstElementChild as HTMLElement];
  const [dread, marked] = [element("dread"), element("marked")];
  const [brew, omen] = [element("brew"), element("omen")];
  const [boss, bossName, bossBar] = [element("boss"), element("boss-name"), element("boss-bar")];
  const [ability, abilityIcon] = [element("ability"), element("ability-icon")];
  const [own, ownIcon] = [element("weapon"), element("weapon-icon")];
  const pactSlot = element("owing");
  pactSlot.addEventListener("animationend", () => pactSlot.classList.remove("changed"));
  const [runTime, carrying] = [element("run-time"), element("carrying")];
  const worth = carrying.lastElementChild as HTMLElement;
  const [armSlot, armIcon, armCount] = [element("arm"), element("arm-icon"), element("arm-count")];
  const letterSlot = element("letter");
  const letterTally = letterSlot.querySelector<HTMLElement>(".tally")!;
  const errandCard = element("errand-card");
  const [cardName, cardAsks, cardPays] = ["name", "asks", "pays"].map((part) =>
    element(`errand-${part}`),
  );
  /** The errand whose letter has been laid open, and when it is put away by itself: never if a key opened it, 0 once it is away. */
  let [read, shutAt] = [undefined as Job | undefined, 0];
  /** Whether the errand's deed was done when last looked, to say so once. */
  let [deedDone, doneSince] = [false, -Infinity];
  /** Whether the errand is half done, and since when: said once, halfway, so it is not forgotten. */
  let [halfway, halfwaySince, halfwayLine] = [false, -Infinity, ""];
  let lastHealth = 0;
  // The styles run the letter's bar down and shrink it away in the same times as are kept here.
  errandCard.style.setProperty("--lies", `${LETTER_MS}ms`);
  errandCard.style.setProperty("--leaves", `${LETTER_AWAY_MS}ms`);
  const layOpen = (timed: boolean) => {
    shutAt = timed ? performance.now() + LETTER_MS : Infinity;
    errandCard.style.transform = "";
    errandCard.classList.remove("away");
    errandCard.classList.toggle("timed", timed);
    errandCard.hidden = false;
  };
  /** Shrinks the letter into its slot in the bar. */
  const putAway = () => {
    if (shutAt === 0) return;
    shutAt = 0;
    const [from, to] = [errandCard.getBoundingClientRect(), letterSlot.getBoundingClientRect()];
    const x = to.left + to.width / 2 - (from.left + from.width / 2);
    const y = to.top + to.height / 2 - (from.top + from.height / 2);
    errandCard.style.transform = `translate(calc(-50% + ${x}px), ${y}px) scale(0.1)`;
    errandCard.classList.add("away");
    // An errand that asks for his coin points at the slot it is borrowed from.
    if (read === Job.DeepInDebt) pactSlot.classList.add("changed");
    setTimeout(() => (errandCard.hidden = shutAt === 0), LETTER_AWAY_MS);
  };
  letterSlot.addEventListener("click", () => press("l"));
  // L lays the letter open again and puts it away, and a blow struck puts it away too.
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (repeat || read === undefined) return;
    if (key === " " || key.toLowerCase() === "j") putAway();
    if (key.toLowerCase() !== "l") return;
    if (shutAt) putAway();
    else layOpen(false);
  });
  const [abilityName, abilityKey] = [element("ability-name"), element("ability-key")];
  let escaped = localStorage.getItem(ESCAPED_KEY) !== null;
  /** When the Hoarder that is about was first seen, on the page's clock. */
  let hoarderSince: number | undefined;
  /** When the first imp of this run was sent after the hero. */
  let dunnedSince: number | undefined;
  /** When the dungeon's master was first seen awake. */
  let masterSince: number | undefined;
  let [found, dropped, foundSince] = [Gear.None, Gear.None, 0];
  /** When the hero was told why their blow rang off a shell. Once for each browser. */
  let shellSince = localStorage.getItem(SHELL_KEY) !== null ? -Infinity : undefined;
  /** When the hero first held a fragment. */
  let fragmentSince: number | undefined;
  /** The arm the hero carries, and since when. */
  let [armed, armedSince] = [Gear.None, 0];
  /** What each rival held a moment ago, and the last sale one of them made, and when. */
  let pouches = new Map<number, bigint[]>();
  let [sale, soldSince] = ["", 0];
  let [roomOwed, roomOwedSince] = [0n, 0];
  /** When the hero first held each good: said once, like the fragment. */
  const firstOf: (number | undefined)[] = [];

  /**
   * The turns of a run that are shouted across the screen for a moment, each
   * with whether it has come to pass. A banner goes up when one of them
   * turns true while the page watches, never for what it finds already so.
   */
  const banner = element("banner");
  const shout = banner.firstElementChild!.firstElementChild!;
  const under = banner.lastElementChild!;
  /**
   * Three of them are drawn: `drawn` names the picture that stands for the
   * word. What only warns is `minor`, and said small, clear of the fight.
   */
  type Turn = {
    has: () => boolean;
    /** The word, the line under it, and the sum that line opens with, if it has one. */
    says: () => [string, string, string?];
    colour: string;
    drawn?: "liquidated" | "escaped" | "fell" | "locked" | "called" | "opened" | "minor";
  };
  /** Whether the hero is still in the dungeon: the warnings are for nobody else. */
  const below = () => !!session.player && session.isInside(session.player);
  const walkedOut: Turn = {
    has: () => !!session.player?.leftAtSlot,
    says: () => {
      const out = session.leftWith();
      return ["Escaped", `to your wallet · ${against(out, session.run!.purse)}`, coins(out)];
    },
    colour: "var(--amber)",
    drawn: "escaped",
  };
  /** The first of them are how a run ends for the hero. */
  const ENDINGS = 3;
  const turns: Turn[] = [
    {
      has: () => session.collected() > 0n,
      says: () => [
        "Liquidated",
        "to the Usurer. Now he comes for you.",
        `−${coins(session.collected())}`,
      ],
      colour: "var(--violet)",
      drawn: "liquidated",
    },
    walkedOut,
    {
      has: () => session.health() === 0 && !session.player?.leftAtSlot,
      says: () => {
        // What stays below is known now. What comes home is the Usurer's to count.
        const lost = (session.run!.purse * (100n - KEPT_ON_DEATH_PERCENT)) / 100n;
        // With a debt open, what is left is his to count.
        const kept = session.keptBelow();
        const rest =
          kept === undefined
            ? " · your debt comes out of the rest"
            : ` · you keep ${coins(kept)} of your ${coins(session.run!.purse)}`;
        return [
          session.slain() ? "Struck down" : "You fell",
          `stays below${rest}`,
          `−${coins(lost)}`,
        ];
      },
      colour: "var(--ember)",
      drawn: "fell",
    },
    {
      has: () => below() && session.overtimeLeft() !== undefined,
      says: () => ["The hounds are loose", "The toll climbs. Run for the gate."],
      colour: "var(--ember)",
    },
    {
      has: () => below() && (session.overtimeLeft() ?? Infinity) <= WARNING_SECONDS,
      says: () => [`The gate shuts in ${WARNING_SECONDS}`, "Whoever is still inside stays there"],
      colour: "var(--ember)",
    },
    {
      has: () => below() && session.gateOpensIn() === 0 && session.secondsLeft() <= WARNING_SECONDS,
      says: () => [`Time is up in ${WARNING_SECONDS}`, "Then the Usurer looses his hounds"],
      colour: "var(--ember)",
      drawn: "minor",
    },
    {
      has: () => below() && session.gateOpensIn() === 0,
      // Alone the toll is small from the start. In company it starts high,
      // and whoever walks out at once leaves most of what they made with it.
      says: () => [
        "The gate is open",
        session.run?.room === RoomSize.Solo
          ? "Get out. Fall now and you lose all you made."
          : "The toll falls while you wait. Fall and you lose all you made.",
      ],
      colour: "var(--verdigris)",
      drawn: "opened",
    },
    {
      // Only a loan is called in. What an arm has cost is owed at the gate.
      has: () => session.gateOpensIn() === 0 && session.debt() > 0n && !!session.player?.borrowed,
      says: () => ["Loans called in", "His imps are coming for your purse"],
      colour: "var(--violet)",
      drawn: "called",
    },
    {
      has: () => session.master() !== undefined,
      says: () => [
        `${DUNGEONS[session.run!.dungeon].master} wakes`,
        "Every blow knocks gold off him",
      ],
      colour: "var(--bone)",
      drawn: "minor",
    },
  ];
  /**
   * A hero the Usurer liquidated who still walked out: the word stays his,
   * and the line under it says they got out, with what is left.
   */
  const gotOut: Turn = {
    has: () => true,
    says: () => {
      const out = session.leftWith();
      return ["Liquidated", "but you got out with it", coins(out)];
    },
    colour: "var(--violet)",
    drawn: "liquidated",
  };
  /** Time ran out on a hero who was still below: the one turn that ends the run it is shouted in. */
  const locked: Turn = {
    has: below,
    says: () => ["Locked in", "The gate is shut, and you are still below"],
    colour: "var(--ember)",
    drawn: "locked",
  };
  let came: boolean[] | undefined;
  /** The loan owed when the panel was last drawn: when it doubles, its bar cracks. */
  let loanBefore = 0n;
  let lowered = 0;
  /** Turns that came to pass while another banner was up, and when the one that is up comes down. */
  const queued: Turn[] = [];
  let upUntil = 0;
  const shoutTurns = () => {
    const playing = session.stage === "playing";
    // A run only ends over a hero still inside when its time is up.
    const shut = !!came && session.stage === "leaving" && locked.has();
    const now = playing ? turns.map((turn) => turn.has()) : undefined;
    const before = came;
    came = now;
    if (!playing) queued.length = 0;
    if (shut) queued.push(locked);
    else if (now && before) queued.push(...turns.filter((_, i) => now[i] && !before[i]));
    // One at a time, each with the screen to itself. How a run ends for the
    // hero waits for nothing, and nothing else is worth saying after it.
    const end = queued.find((turn) => turn === locked || turns.indexOf(turn) < ENDINGS);
    if (end) queued.length = 0;
    else if (performance.now() < upUntil) return;
    const next = end ?? queued.shift();
    if (!next) return;
    // Walking out does not undo a liquidation: it is said under its word, not over it.
    const news = next === walkedOut && session.collected() > 0n ? gotOut : next;
    // The word for an ending stands until the results come up over it.
    const stays = end ? ENDING_MS : BANNER_MS;
    upUntil = performance.now() + stays;
    const [word, line, sum] = news.says();
    shout.textContent = word;
    // The sum comes first and larger, in the colour of what it is.
    const amount = document.createElement("b");
    amount.textContent = sum ?? "";
    under.replaceChildren(...(sum ? [amount, ` ${line}`] : [line]));
    banner.style.color = news.colour;
    banner.className = news.drawn ?? "";
    banner.classList.toggle("kept", news === gotOut);
    // Hidden and shown again, so that one banner after another starts its fading anew.
    banner.hidden = true;
    void banner.offsetWidth;
    banner.hidden = false;
    clearTimeout(lowered);
    lowered = window.setTimeout(() => (banner.hidden = true), stays);
  };
  let offered = "";
  // One slot for the fragments of all three colours: a column each, filling from the bottom.
  const shards = document.createElement("span");
  shards.id = "shards";
  const columns = POTIONS.map(() => shards.appendChild(document.createElement("i")));
  const filled = POTIONS.map(() => 0);
  brew.append(shards);
  // A chip for each potion that can be drunk or brewed: its picture and its key.
  const chips = POTIONS.map(({ potion, key, name, icon }) => {
    const [chip, picture, says] = [
      document.createElement("span"),
      new Image(),
      document.createElement("span"),
    ];
    picture.src = `/assets/ui/${icon}.png`;
    picture.alt = `${name} fragments`;
    chip.title = `${key.toUpperCase()} brews ${name}`;
    chip.addEventListener("click", () => press(key));
    chip.append(picture, says);
    brew.append(chip);
    return { potion, key, chip, says };
  });

  // The dungeon the Tollkeeper lets the player down to: the one they chose last.
  let dungeon: Dungeon = Number(localStorage.getItem(DUNGEON_KEY));
  if (!(dungeon in DUNGEONS)) dungeon = Dungeon.OldMint;
  const ways = (Object.keys(DUNGEONS).map(Number) as Dungeon[]).map((way) => {
    const button = document.createElement("button");
    const picture = new Image();
    const { meets, twist, boss, skulls } = WAYS[way];
    [picture.src, picture.alt] = [`/assets/ui/maps/pic_${DUNGEONS[way].files}_384x192.png`, ""];
    const hard = tag("span", "", "skulls");
    hard.style.backgroundPositionX = `${(skulls - 1) * 50}%`;
    hard.title = `${skulls} of 3 skulls`;
    const name = tag("b", DUNGEONS[way].name);
    name.append(hard);
    const master = tag("span", DUNGEONS[way].master, "master");
    const face = new Image();
    [face.src, face.alt] = [`/assets/ui/boss_${boss}_104.png`, ""];
    master.prepend(face);
    button.append(picture, name, tag("span", meets), master, tag("i", twist));
    button.addEventListener("click", () => choose(way));
    return { way, button };
  });
  const choose = (chosen: Dungeon) => {
    dungeon = chosen;
    localStorage.setItem(DUNGEON_KEY, String(chosen));
    for (const { way, button } of ways) {
      button.classList.toggle("chosen", way === chosen);
      button.setAttribute("aria-pressed", String(way === chosen));
    }
  };
  choose(dungeon);
  element("ways").append(...ways.map(({ button }) => button));

  /** Set from the choice of a room until it is open or was called off. */
  let opening = false;
  /** The room last gone down to from this page, for going down again. */
  let lastRoom: RoomSize | undefined;
  const enter = (room: RoomSize) => {
    if (opening) return;
    lastRoom = room;
    onEnter();
    void session.enter(room, dungeon);
    opening = session.stage === "entering";
  };
  element("rooms").append(
    ...ROOMS.map(([room, name, what], i) => {
      const button = document.createElement("button");
      const key = Object.assign(document.createElement("kbd"), { textContent: String(i + 1) });
      const about = Object.assign(document.createElement("small"), { textContent: what });
      // How many go down, drawn: one, two, four or eight figures.
      const figures = tag("span", "", "figures");
      figures.style.backgroundPositionX = `${(i * 100) / (ROOMS.length - 1)}%`;
      button.append(key, name, figures, about);
      button.addEventListener("click", () => enter(room));
      return button;
    }),
  );
  document.addEventListener("keydown", ({ key, repeat }) => {
    const way = ROOMS[Number(key) - 1];
    if (way && !repeat && !descend.hidden) enter(way[0]);
  });
  const stake = `Every run stakes a purse of ${coins(PURSE)} HELLER. With others, you meet whoever else is waiting, and bots take the empty seats.`;
  /** Said once, before the first run with an arm: what the run takes out of it. */
  const armWarned = () => localStorage.getItem(ARM_WARNED_KEY) !== null;
  const stakeLine = () => {
    const arm = session.wardrobe(2).wears;
    const { name, arm: kind } = arm ? GEAR[arm.gear] : { name: "", arm: undefined };
    const warning =
      kind && arm?.charges?.left && !armWarned()
        ? ` ${name} goes down with you, and loses ${Math.min(kind.aRun, arm.charges.left)} of its ${kind.use}s this run, used or not.`
        : "";
    write(element("stake"), stake + warning);
  };
  stakeLine();
  start.addEventListener("click", () => {
    onEnter();
    void session.start();
  });
  // At the Exchange's stall and at the board of debtors E opens their page, and is not the next debtor's.
  const opens = () => (session.inRun() || !town.station ? undefined : PAGES[town.station]);
  const pick = showDebtors(session, () => opens() !== undefined);
  const showShelf = townShop(session, () => !stall.hidden);
  document.addEventListener("keydown", ({ key, repeat }) => {
    const page = opens();
    if (!repeat && key.toLowerCase() === "e" && page) element(page.button).click();
  });
  // So does the button a touched screen shows for E.
  act.addEventListener("click", () => {
    if (reopen()) return;
    const page = opens();
    if (page) element(page.button).click();
  });
  element("turn-back").addEventListener("click", () => void session.leaveLobby());
  invite.addEventListener("click", async () => {
    const link = new URL(location.href);
    link.search = new URLSearchParams({ room: session.door() ?? "" }).toString();
    // Not every browser lets a page copy.
    const copied = await navigator.clipboard.writeText(link.href).then(
      () => true,
      () => false,
    );
    invite.textContent = copied ? "Copied" : "Could not copy";
    setTimeout(() => (invite.textContent = "Copy invitation"), 1500);
  });
  // A loan is signed with its number key or a click. E pays the toll at the
  // gate and sells the dust at the Merchant's. Q throws coins at the Usurer,
  // B puts a bounty on a rival's head and F, G and H brew the potions.
  document.addEventListener("keydown", ({ key, repeat }) => {
    if (repeat) return;
    if (!pact.hidden) sign(Number(key) - 1);
    if (key.toLowerCase() === "q") session.throwCoins();
    if (key.toLowerCase() === "b") bountyKey();
    const brews = POTIONS.find((potion) => potion.key === key.toLowerCase());
    if (brews) session.brew(brews.potion);
    if (key.toLowerCase() !== "e") return;
    if (!exit.hidden) session.walkOut();
    if (!trade.hidden) session.sell();
  });
  pay.addEventListener("click", () => session.walkOut());

  /** Calls off a bounty aimed at a head that can no longer take it. */
  const outOfReach = (seat: number) => {
    aimed = undefined;
    const rival = session.rivals().find((player) => player.seat === seat);
    const name = rival ? session.nameOf(rival) : "That rival";
    const line = { bits: [`${name} is out of reach. Nothing was paid.`] };
    pledged = { line, until: performance.now() + PLEDGED_MS };
  };

  /**
   * The first B aims a bounty at the head its hint names, the second puts
   * it there. One that cannot be put yet shakes its hint, which says why.
   */
  const bountyKey = () => {
    const now = performance.now();
    if (aimed) {
      const { seat } = aimed;
      aimed = undefined;
      // The rival is gone or their head is full. What the hero's own purse lacks, the hint says.
      const rival = session.bountyTarget(seat)?.rival;
      if (!rival) {
        outOfReach(seat);
        return;
      }
      const [name, sum] = [session.nameOf(rival), session.bounty()];
      const sending = session.placeBounty(seat);
      if (sending) {
        const tell = (line: Line) => (pledged = { line, until: performance.now() + PLEDGED_MS });
        // It is only told as put once the program has taken it: two can reach for the last room on a head.
        tell({ bits: [{ coin: sum }, ` on its way to ${name}'s head…`] });
        sending.then(
          () => {
            tell({
              bits: [{ coin: sum }, ` on ${name}'s head. Whoever strikes them down collects it.`],
              tone: "ember",
            });
            chime("coin_pickup");
          },
          // Only a refusal is sure to have cost nothing. A send with no answer may still have gone through.
          (error) => {
            const said =
              error instanceof Refused
                ? `${error.message.replace(/\.$/, "")}. Nothing was paid.`
                : "The rollup did not answer. Your purse shows whether it went through.";
            tell({ bits: [said] });
          },
        );
        return;
      }
    } else if (aimable !== undefined) {
      aimed = { seat: aimable, until: now + AIMED_MS };
      return;
    }
    if (!status.classList.contains("dim")) return;
    status.classList.remove("refused");
    void status.offsetWidth;
    status.classList.add("refused");
  };
  sell.addEventListener("click", () => session.sell());

  /**
   * Signs for one of the loans on offer: his seal is pressed on its slip,
   * and lifts again if he turns the loan down.
   */
  const sign = (which: number) => {
    const offer = session.offers()[which];
    const slip = loans.children[which];
    if (!offer || !slip) return;
    slip.classList.add("signed");
    setTimeout(() => slip.classList.remove("signed"), SEAL_MS);
    session.borrow(offer.amount);
  };

  /** The Usurer's panel, while the hero stands at his stall. */
  const deal = () => {
    const offers = session.offers();
    const words =
      offers.length > 0
        ? `Short of coin? Sign here. When the gate opens I call it in: my imps come for your purse, and the debt doubles every ${Math.round(session.callInEvery())} seconds.`
        : noLoan(session);
    if (!present(pact, session.atStall() && words !== "")) return;
    write(line, words);
    // The buttons are only made anew when the loans on offer change, not as their interest ticks.
    const now = offers.map((offer) => offer.amount).join();
    if (now !== offered) {
      offered = now;
      const carried = session.carried();
      loans.replaceChildren(
        ...offers.map((offer, i) => {
          const slip = offerSlip(offer, i + 1, carried);
          slip.addEventListener("click", () => sign(i));
          return slip;
        }),
      );
    }
  };

  /** The Merchant's panel, while the hero stands at his stall. */
  const haggle = () => {
    showShop();
    if (!present(trade, session.atMerchant() && session.health() > 0)) return;
    write(bid, merchant(session));
    const all = session.bidForAll();
    sell.hidden = all === 0n;
    write(sell, `${TOUCHED ? "" : "E · "}Sell it all for ${running(all)}`);
    for (const { good, quote, carried, sell: one } of goods) {
      const [held, paid, rising] = [session.holds(good), session.bid(good), session.rising(good)];
      write(quote, `${aPiece(good, session.price(good))} ${rising ? "▲" : "▼"}`);
      quote.className = rising ? "rising" : "falling";
      write(
        carried,
        held > 0n ? `You carry ${pieces(good, held)} = ${running(paid)}` : "None on you",
      );
      one.hidden = paid === 0n;
    }
  };

  /** The Tollkeeper's panel, while the hero stands in front of the gate. */
  const leave = () => {
    const words = session.atGate() ? tollkeeper(session) : "";
    if (!present(exit, words !== "")) return;
    write(toll, words);
    pay.hidden = (session.wayOut()?.home ?? -1n) < 0n;
  };

  /**
   * What a line of news is about, for its colour: the Usurer's own threats
   * in violet, danger in ember, good news in verdigris, and the market and
   * the rest in bone.
   */
  let tone: "plain" | "usurer" | "danger" | "good" = "plain";
  const told = (about: typeof tone, line: string) => {
    tone = about;
    return line;
  };
  /** Set while the line is about the market, which has one quiet for all its news. */
  let market = false;
  const traded = (line: string) => {
    market = true;
    return line;
  };
  /** The kind of line on screen, since when, and until when each kind keeps quiet. */
  let [shownKind, shownSince] = ["", 0];
  const quietUntil = new Map<string, number>();
  /**
   * Lets a line be read, and then fades it: the same kind of line, figures
   * aside, does not come back for a while however long it stays true.
   */
  const briefly = (line: string): string => {
    if (line === "") return "";
    const now = performance.now();
    const kind = market ? "market" : line.replace(/[\d.,▲▼]+/g, "#");
    if (now >= (quietUntil.get(kind) ?? 0)) {
      [shownKind, shownSince] = [kind, now];
      quietUntil.set(kind, now + LINE_MS + LINE_QUIET_MS);
      omen.getAnimations().forEach((animation) => animation.cancel());
      omen.animate(
        [
          { opacity: 0 },
          { opacity: 1, offset: 0.06 },
          { opacity: 1, offset: 0.84 },
          { opacity: 0 },
        ],
        { duration: LINE_MS, fill: "forwards" },
      );
    }
    return kind === shownKind && now - shownSince < LINE_MS ? line : "";
  };
  /** A turn of the market is news for a while, and then the market is left alone for a while. */
  let [turned, turnedAt] = ["", -Infinity];
  /** What the Merchant paid for each good a second ago, to say what a rival's sale cost the hero. */
  let [bids, bidsAt] = [GOODS.map(() => 0n), 0];

  /**
   * News of the dungeon, one thing at a time: its master waking, a
   * Hoarder that woke, the first imp sent after the hero, the Usurer's
   * patience running out, coins a Pinchbat holds, or else what the room
   * owes him.
   */
  const news = (): string => {
    tone = "plain";
    market = false;
    if (deedDone && performance.now() - doneSince < DEED_NEWS_MS) {
      return told("good", "Errand done. Walk out to keep it.");
    }
    if (halfway && performance.now() - halfwaySince < DEED_NEWS_MS) return halfwayLine;
    // A blow that only rings dull is explained the first time, or it reads as a bug.
    if (shellSince === undefined && session.shrugged) {
      shellSince = performance.now();
      localStorage.setItem(SHELL_KEY, "1");
    }
    if (shellSince !== undefined && performance.now() - shellSince < NEWS_SECONDS * 1000) {
      return told("danger", "A Safeback's shell stops blows from the front. Get behind it.");
    }
    const find = session.player?.find ?? Gear.None;
    if (find !== found) [dropped, found, foundSince] = [found, find, performance.now()];
    if (find !== Gear.None && performance.now() - foundSince < NEWS_SECONDS * 1000) {
      // The hammer needs both hands: what a chest held is left behind for it.
      if (dropped !== Gear.None) {
        return `You drop ${GEAR[dropped].name}. ${GEAR[find].name} needs both hands.`;
      }
      return `A find: ${GEAR[find].name}. Carry it out, and its pawn ticket is yours.`;
    }
    const dungeon = session.run?.dungeon ?? Dungeon.OldMint;
    const master = session.master()?.monster;
    masterSince = master ? (masterSince ?? performance.now()) : undefined;
    if (master && performance.now() - masterSince! < NEWS_SECONDS * 1000) {
      const where = compass(master.x - session.hero.x, master.y - session.hero.y);
      // In some runs the Alpha and the Dragon have their arm on them, and not their trophy.
      const leaves = session.monsters?.leaves ?? Gear.None;
      const armed = leaves === Gear.Lash || leaves === Gear.Blade;
      const carries = armed ? ` He carries ${GEAR[leaves].name}.` : "";
      const awake = `${DUNGEONS[dungeon].master} is awake to the ${where}. ${MASTER_NEWS[dungeon].awake}${carries}`;
      return told("danger", awake);
    }
    if ((session.masterWakesIn() ?? Infinity) <= MASTER_WARNING_SECONDS) {
      return told("danger", MASTER_NEWS[dungeon].stirs);
    }
    if (session.moonIsUp()) {
      return told("danger", "The moon is up. The Werewolves have gone mad under it.");
    }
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
      const sent = "The Usurer has sent an imp after you. Every blow it lands takes a fee.";
      return told("usurer", sent);
    }
    if (open && session.gateOpenFor() < NEWS_SECONDS) {
      return told("usurer", "His patience is gone. The dungeon wakes.");
    }
    // While the hounds are out nothing else is news.
    const waves = session.houndWaves();
    if (waves > 0 && session.overtimeLeft() !== undefined) {
      return told("usurer", HOUND_NEWS[waves - 1]);
    }
    const stolen = session.stolen();
    if (stolen > 0n) {
      const thief = THIEVES[session.run!.dungeon];
      const robbed = `${thief[0].toUpperCase()}${thief.slice(1)} has ${coins(stolen)} of your HELLER. Kill it to get them back.`;
      return told("danger", robbed);
    }
    // What the hero's own pouch was worth a moment ago, good by good.
    if (performance.now() - bidsAt >= 1000) {
      [bids, bidsAt] = [GOODS.map(({ good }) => session.bid(good)), performance.now()];
    }
    // A pouch that empties while its hero lives and stays has been sold.
    const rivals = session.rivals().filter((rival) => session.isInside(rival));
    for (const rival of rivals) {
      const had = pouches.get(rival.seat) ?? [];
      const sold = GOODS.find(({ good }) => rival.loot[good] === 0n && (had[good] ?? 0n) > 0n);
      if (!sold) continue;
      const lot = `${pieces(sold.good, had[sold.good])} ${sold.name}`;
      // Whoever carries the same good is told what the sale cost them.
      const mine = session.player?.loot[sold.good] ?? 0n;
      const lost = bids[sold.good] - session.bid(sold.good);
      const cost =
        mine > 0n && lost > 0n
          ? ` · your ${pieces(sold.good, mine)} ${sold.name} lost ${running(lost)}`
          : "";
      [sale, soldSince] = [`${session.nameOf(rival)} dumped ${lot} ▼${cost}`, performance.now()];
    }
    pouches = new Map(rivals.map((rival) => [rival.seat, [...rival.loot]]));
    if (sale && performance.now() - soldSince < SALE_SECONDS * 1000) return traded(sale);
    // Where a tide turns to next, a few seconds before it does.
    const turns = GOODS.map((entry) => {
      const by = session.turn(entry.good) ?? 0n;
      const band = entry.band[1] - entry.band[0];
      return { ...entry, by, share: ((by < 0n ? -by : by) * 100n) / band };
    })
      // Of two tides that turn, the one of a good the hero carries is the news.
      .map((turn) => ({ ...turn, mine: (session.player?.loot[turn.good] ?? 0n) > 0n }))
      .filter((turn) => turn.share >= TURN_NEWS_PERCENT)
      .sort((a, b) => Number(b.mine) - Number(a.mine) || Number(b.share - a.share))[0];
    const since = performance.now() - turnedAt;
    if (turns && since >= MARKET_QUIET_SECONDS * 1000) {
      turned = turns.by > 0n ? `${turns.up}: ${turns.name} ▲` : `${turns.down}: ${turns.name} ▼`;
      turnedAt = performance.now();
    }
    if (performance.now() - turnedAt < NEWS_SECONDS * 1000) return traded(turned);
    // Said to whoever has not got out yet: what the first fragment is for.
    const held = session.fragments()?.held.some((count) => count > 0) ?? false;
    if (held) fragmentSince ??= performance.now();
    if (!escaped && fragmentSince && performance.now() - fragmentSince < NEWS_SECONDS * 1000) {
      const takes = session.fragments()!.takes;
      return `A fragment. ${takes} of a colour brew a potion.`;
    }
    // The first plate and the first feather of a run: what they are and where they come from.
    for (const { good, name, from } of GOODS.slice(1)) {
      if ((session.player?.loot[good] ?? 0n) > 0n) firstOf[good] ??= performance.now();
      const since = firstOf[good];
      if (since !== undefined && performance.now() - since < NEWS_SECONDS * 1000) {
        return `${name[0].toUpperCase()}${name.slice(1)}. ${from}, and the Merchant pays for it.`;
      }
    }
    // And what the figure over an arm's slot counts, when one is first in hand.
    const { gear, left } = session.arm() ?? { gear: Gear.None, left: 0 };
    if (gear !== armed) [armed, armedSince] = [gear, performance.now()];
    if (gear !== Gear.None && performance.now() - armedSince < NEWS_SECONDS * 1000) {
      // The two that are paid for say what each use costs.
      const { name } = GEAR[gear];
      if (gear === Gear.Blade) {
        return `${name}: ${left} blows left. Each adds ${coins(BLADE_PRICE)} HELLER to what you owe.`;
      }
      if (gear === Gear.Lash) {
        return `${name}: T cracks it, ${left} left. Each crack adds ${coins(LASH_PRICE)} HELLER to what you owe.`;
      }
      return `${name}. T uses it: ${left} left in it.`;
    }
    // Once the gate is open the Tollkeeper buys what is left on the way out.
    const high = GOODS.find(({ good, band: [low, top] }) => {
      const worth = session.bid(good) >= WORTH_THE_WALK;
      return worth && (session.price(good) - low) * 100n >= (top - low) * HIGH_PRICE_PERCENT;
    });
    if (high && session.gateOpensIn() > 0 && !session.atMerchant()) {
      const paid = running(session.bid(high.good));
      const name = `${high.name[0].toUpperCase()}${high.name.slice(1)}`;
      const stands = high.name.endsWith("s") ? "are" : "is";
      return traded(`${name} ${stands} high: the Merchant pays ${paid} for yours now.`);
    }
    // Said to whoever has not got out yet, once the run is under way: where coin can be had.
    const toGate = session.gateOpensIn();
    const lends = session.debt() === 0n && session.offers().length > 0;
    if (!escaped && lends && toGate <= LOAN_HINT_AT && toGate > LOAN_HINT_AT - NEWS_SECONDS) {
      return "Short of coin? The Usurer's stall lends. A debt doubles once the gate is open.";
    }
    if (open) return "";
    // What the room owes is said when it changes, and then the line is left empty.
    const owed = session.roomOwes();
    if (owed !== roomOwed) [roomOwed, roomOwedSince] = [owed, performance.now()];
    if (owed === 0n || performance.now() - roomOwedSince >= NEWS_SECONDS * 1000) return "";
    return told("usurer", `The room owes ${coins(owed)}. The dungeon stirs.`);
  };

  /** A square for each of the others: dim once they have fallen, hollow once they are out. */
  const others = () => {
    const rivals = session.rivals().map((rival) => ({
      colour: SEAT_COLOURS[rival.seat],
      name: session.nameOf(rival),
      state: rival.leftAtSlot ? "gone" : session.healthOf(rival) === 0 ? "fallen" : "",
    }));
    const now = JSON.stringify(rivals);
    if (now === listed) return;
    listed = now;
    const told: Record<string, string> = { gone: " · out", fallen: " · fell", "": " · below" };
    roster.replaceChildren(
      ...rivals.map(({ colour, name, state }) => {
        const square = document.createElement("i");
        square.className = state;
        square.style.setProperty("--seat", `#${colour.toString(16)}`);
        square.title = name + told[state];
        square.setAttribute("aria-label", square.title);
        return square;
      }),
    );
  };

  // The price on the hero's head as last seen, and until when its rise is told.
  let [onHead, warnedUntil] = [0n, 0];

  const drawAll = () => {
    // The run stays on screen while it is brought home, so the last blow can be seen.
    const inRun = session.inRun();
    hud.hidden = !inRun;
    // The grey of a fall belongs to the run: the square has its colours back.
    if (!inRun) {
      document.body.classList.remove("fallen");
      [onHead, aimed, pledged, aimable] = [0n, undefined, undefined, undefined];
      session.aimedAt = undefined;
    }
    // How a run ended is told over the dungeon it ended in, and its sums
    // follow on the same card over the square.
    const storied = showStory();
    square.hidden = inRun;
    // A shut window is asked for again with E, or on a touched screen with its button.
    const talk = asking();
    const talking = talk && talks.get(talk);
    if (inRun) {
      const out = session.isWatching();
      const playing = session.stage === "playing" && !out;
      act.hidden = !talking;
      if (talking) write(act, talking);
      const chest =
        playing && session.chest() && !session.picks()
          ? `${TOUCHED ? "Use" : "E"} · Open the chest`
          : "";
      // A price put on the hero's head is told for a moment, then stays over it.
      const now = performance.now();
      const onMe = playing ? session.bountyOn() : 0n;
      if (onMe > onHead) {
        warnedUntil = now + WARNED_MS;
        chime("seal_press");
        marked.classList.remove("struck");
        void marked.offsetWidth;
        marked.classList.add("struck");
      }
      onHead = onMe;
      const warning = onMe > 0n && now < warnedUntil ? onYourHead(onMe) : undefined;
      // The letter is read in peace: a bounty can wait the moment it lies open.
      const reading = !errandCard.hidden;
      const bounty = reading ? undefined : bountyHint(session);
      // An aimed bounty stays on the head it was aimed at, for as long as that head can take it.
      if (aimed && now >= aimed.until) aimed = undefined;
      const target = aimed && session.bountyTarget(aimed.seat)?.rival;
      if (aimed && !target) outOfReach(aimed.seat);
      session.aimedAt = aimed?.seat;
      if (pledged && now >= pledged.until) pledged = undefined;
      const aiming = target ? aimedLine(session, target) : undefined;
      // A bounty that waits for its second B is said over everything, even a price on the hero's own head.
      const bountyNews = aiming ?? pledged?.line;
      const hint =
        aiming ??
        warning ??
        pledged?.line ??
        (chest ? { bits: [chest] } : talking ? { bits: [said(talking)] } : bounty?.line);
      // What is waited for at the end of a run is said once, on the results.
      const leaving = session.stage === "leaving";
      status.hidden = leaving || (playing && !hint);
      // The fallen are offered their slayer's head, which says who struck them down.
      const shown = out ? (bountyNews ?? bounty?.line) : hint;
      say(status, shown ?? { bits: [out ? watching(session) : session.note] });
      // B aims only at the head its hint names on the screen.
      aimable = bounty && shown === bounty.line ? bounty.seat : undefined;
      // Whoever is out and watches sees how he fares, too.
      const master = session.stage === "playing" ? session.master() : undefined;
      // His bar is up while he is on the screen, not all across the map.
      // Whoever only watches has no place of their own to measure from.
      const inSight =
        !!master &&
        Math.abs(master.monster.x - session.hero.x) <= IN_SIGHT.across &&
        Math.abs(master.monster.y - session.hero.y) <= IN_SIGHT.down;
      // A banner has the screen to itself: the nameplate steps aside for it.
      boss.hidden = !master || (!out && !inSight) || !banner.hidden;
      if (master) {
        write(bossName, DUNGEONS[session.run!.dungeon].master);
        bossBar.style.width = `${Math.ceil(master.left * 100)}%`;
      }
      others();
      showHearts(hearts, session.health(), session.fullHealth());
      if (session.stage === "playing" && session.run?.phase === Phase.Running) {
        const overtime = session.overtimeLeft();
        const opensIn = session.gateOpensIn();
        // Until the gate opens it is the wait for it that counts, and the run's own time stands under it.
        write(time, clock(opensIn > 0 ? opensIn : (overtime ?? session.secondsLeft())));
        time.classList.toggle("overtime", overtime !== undefined);
        way.classList.toggle("climbing", overtime !== undefined);
        if (opensIn > 0) {
          write(way, "Fill your purse");
        } else {
          const [words, sum] = wayOut(session);
          if (way.textContent !== `${words} ${sum}`)
            way.replaceChildren(`${words} `, tag("b", sum));
        }
        // Time is up: what the purse holds is what the hounds are after.
        hud.classList.toggle("hunted", overtime !== undefined);
        write(runTime, `run ${clock(session.secondsLeft())}`);
        time.parentElement!.classList.toggle("before", opensIn > 0);
      }
      const load = playing ? session.bidForAll() : 0n;
      if (playing && session.health() > 0) lostBelow = load;
      carrying.hidden = load === 0n;
      if (load > 0n) write(worth, glance(load));
      // Through the gate, the purse is what comes home: the toll, the debt and his cut are off it.
      const inPurse = session.player?.leftAtSlot ? session.leftWith() : session.carried();
      write(purse, glance(inPurse));
      // Whoever wants it to the cent points at it.
      const exact = `${coins(inPurse)} HELLER`;
      if (purse.title !== exact) purse.title = exact;
      const wanted = session.wanted();
      for (const { good, name, chip, held, price } of goods) {
        const rising = session.rising(good);
        write(price, `${aPiece(good, session.price(good))}${rising ? "▲" : "▼"}`);
        chip.classList.toggle("rising", rising);
        chip.classList.toggle("falling", !rising);
        chip.classList.toggle("wanted", good === wanted);
        const has = session.holds(good);
        // What is carried comes first: it is what a sale is decided by.
        const count = `×${pieces(good, has).replace(/\.0$/, "")}`;
        if (held.textContent !== count) {
          // Not on the first look at a run, when nothing has changed hands yet.
          if (held.textContent) chip.classList.add("changed");
          held.textContent = count;
        }
        chip.classList.toggle("none", has === 0n);
        const says =
          `${name[0].toUpperCase()}${name.slice(1)}, a piece` +
          (has > 0n ? ` · you carry ${pieces(good, has)}` : "") +
          (good === wanted ? ` · this run is after it: ${TILT_PERCENT}% more` : "");
        if (chip.title !== says) chip.title = says;
      }
      patience.style.width = `${Math.round((1 - session.patience()) * 100)}%`;
      // A slot with nothing in it is marked, and the stylesheet leaves it off the bar.
      const bag = playing ? session.fragments() : undefined;
      const held = bag?.held ?? [];
      shards.classList.toggle("none", !held.some((count) => count > 0));
      const counts = POTIONS.map(
        ({ potion, name }) => `${held[potion] ?? 0} of ${bag?.takes} ${name}`,
      );
      const told = bag ? counts.join(" · ") : "";
      if (shards.title !== told) shards.title = told;
      columns.forEach((column, potion) => {
        // The sheet has a frame for none to three held. Oswin's two fill it as well.
        const frame = bag ? Math.min(3, Math.round(((held[potion] ?? 0) * 3) / bag.takes)) : 0;
        if (frame === filled[potion]) return;
        column.dataset.held = String(frame);
        // A column that fills flashes once.
        column.classList.toggle("brewing", frame === 3);
        filled[potion] = frame;
      });
      for (const { potion, key, chip: shownAs, says } of chips) {
        const dry = bag?.potionsLeft[potion] === 0;
        write(says, bag ? (dry ? "0 left" : chipText(session, potion, key)) : "");
        const brews = !!bag && session.canBrew(potion);
        shownAs.classList.toggle("ready", brews);
        // A potion shows once there is one to drink, to brew, or at work.
        const works = potion !== Potion.Healing && session.worksFor(potion) > 0;
        const empty = !!bag && bag.bottles[potion] === 0 && !brews && !works;
        shownAs.classList.toggle("none", !bag || dry || empty);
        const left = bag ? `${bag.potionsLeft[potion]} more this run` : "";
        if (shownAs.title !== left) shownAs.title = left;
      }
      // The Usurer's letter: sealed until its errand is known, then open, ticked or greyed.
      const [job, self] = [session.errand?.job, session.player];
      const known = playing && job !== undefined && !!session.run && !!self;
      letterSlot.classList.toggle("none", !playing || !session.errand);
      // It lies open by itself when the errand arrives, until a blow lands either way.
      const health = session.health();
      if (!known) {
        [read, shutAt, errandCard.hidden] = [undefined, 0, true];
      } else if (job !== read) {
        read = job;
        layOpen(true);
      } else if (shutAt && (performance.now() > shutAt || health < lastHealth)) {
        putAway();
      }
      // A blow shuts the Merchant's and the Tollkeeper's windows too, so that they never cover a fight.
      if (health < lastHealth) [trade, exit].filter((panel) => !panel.hidden).forEach(close);
      lastHealth = health;
      const deed = known ? deedsFor(job!, session.run!, self!) : undefined;
      // What can no longer be kept: the hero down, the master struck down by another, too few chests left.
      const shut = session.monsters?.chests.filter((chest) => !chest.open).length ?? 0;
      const lost =
        !!deed &&
        (session.slain() ||
          (job === Job.Kingslayer && !deed.done && !session.master() && !session.masterSleeps()) ||
          (job === Job.Locksmith && deed.have! + shut < deed.need!));
      const done = !!deed?.done && !lost;
      letterSlot.classList.toggle("open", known);
      letterSlot.classList.toggle("done", done);
      letterSlot.classList.toggle("lost", lost);
      write(letterTally, deed?.need && !done && !lost ? `${deed.have}/${deed.need}` : "");
      if (done !== deedDone) [deedDone, doneSince] = [done, performance.now()];
      const need = deed?.need ?? 0;
      const half = need >= 2 && !done && !lost && deed!.have! >= Math.ceil(need / 2);
      if (half && !halfway) {
        [halfwaySince, halfwayLine] = [
          performance.now(),
          `${JOB_NAMES[job!]}: ${deed!.have} of ${need}. Halfway there.`,
        ];
      }
      halfway = known && !done && (half || halfway);
      if (known) {
        const asked = asks(job!, session.run!);
        write(cardName, JOB_NAMES[job!]);
        write(cardAsks, asked);
        write(cardPays, coins(refundCap(session.run!)));
        const title = `${JOB_NAMES[job!]}: ${asked} L opens the letter.`;
        if (letterSlot.title !== title) letterSlot.title = title;
      } else if (letterSlot.title) {
        letterSlot.title = "";
      }
      const carried = playing ? session.arm() : undefined;
      armSlot.classList.toggle("none", !carried || carried.left === 0);
      // The blade has no key of its own: it rides on the hero's own blows.
      const armKey = carried?.gear === Gear.Blade ? "" : "T ";
      write(armCount, carried ? `${armKey}×${carried.left}` : "T");
      const picture = carried ? `url("/assets/icons/${ARM_ICONS[carried.gear]}_32.png")` : "";
      if (armIcon.style.backgroundImage !== picture) armIcon.style.backgroundImage = picture;
      own.classList.toggle("none", !playing);
      ability.classList.toggle("none", !playing);
      pactSlot.classList.toggle("owes", session.debt() > 0n);
      pactSlot.title = session.debt() > 0n ? "You owe the Usurer" : "No loan";
      if (session.player) {
        const { hero } = session.player;
        const sheet = `url("/assets/sprites/${DEBTORS[hero].sheet}_48.png")`;
        if (ownIcon.style.backgroundImage !== sheet) ownIcon.style.backgroundImage = sheet;
        const rest = session.abilityRest();
        // Its picture goes grey while it rests.
        const icon = `ability_${DEBTORS[hero].sheet}${rest > 0 ? "_cooling" : ""}_64`;
        if (abilityIcon.dataset.icon !== icon) {
          abilityIcon.dataset.icon = icon;
          abilityIcon.style.backgroundImage = `url("/assets/ui/${icon}.png")`;
        }
        write(abilityName, DEBTORS[hero].ability.name);
        write(abilityKey, rest > 0 ? `${Math.ceil(rest)} s` : "C");
        ability.classList.toggle("ready", rest === 0);
      }
      dread.hidden = session.stage !== "playing" || session.overtimeLeft() === undefined;
      // A hero who has fallen is left alone with their purse: the rest of the bar stands back.
      const inRun = session.stage === "playing" || session.stage === "leaving";
      const fell =
        inRun && !!session.player && !session.player.leftAtSlot && session.health() === 0;
      document.body.classList.toggle("fallen", fell);
      shoutTurns();
      // A banner has the screen to itself, and so has the letter: the news waits.
      const quiet = banner.hidden && errandCard.hidden;
      const word = session.stage === "playing" && quiet ? briefly(news()) : "";
      omen.hidden = word === "";
      write(omen, word);
      if (omen.dataset.tone !== tone) omen.dataset.tone = tone;
      const [owes, loan] = [session.debt(), session.loanOwed()];
      // A loan that has just doubled cracks the bar.
      if (loanBefore > 0n && loan >= 2n * loanBefore) {
        debt.classList.remove("cracked");
        void debt.offsetWidth;
        debt.classList.add("cracked");
        setTimeout(() => debt.classList.remove("cracked"), CRACK_MS);
      }
      loanBefore = loan;
      const hunted = session.hunted();
      // Whoever is out has settled at the gate: the line goes with them.
      debt.hidden = !!session.player?.leftAtSlot || (owes === 0n && !hunted);
      debt.classList.toggle("hunted", hunted);
      if (hunted) {
        // The debt is settled. What is left is to stay ahead of him.
        const throws = session.throwsLeft();
        const coinsLeft = throws > 0 ? ` · Q throws coins (${throws})` : "";
        const left = clock(session.chaseLeft());
        write(
          owed,
          `he took ${running(session.collected())} · he hunts you for ${left}${coinsLeft}`,
        );
        debt.classList.remove("calling", "doomed");
        bar.style.width = afterCall.style.width = "100%";
      } else if (owes > 0n) {
        const call = session.nextCallIn();
        // Only the loan doubles at a call: what an arm cost stays as it is.
        const atCall = call === undefined ? owes : owes + loan;
        // When it doubles is said for as long as it is owed, and louder when that is near.
        // A debt the next call puts over his line is not doubled: it is collected.
        const doomed =
          call !== undefined && atCall * 100n >= session.carried() * BigInt(LIQUIDATION_PERCENT);
        const fate = doomed ? "liquidated" : "doubles";
        const arm = session.arm()?.gear;
        const next =
          call !== undefined
            ? ` · ${fate} in ${clock(call)}`
            : loan === 0n && (arm === Gear.Blade || arm === Gear.Lash)
              ? ` · for the ${arm === Gear.Blade ? "Blade" : "Lash"}`
              : "";
        write(owed, `owes ${running(owes)}${next}`);
        debt.classList.toggle("doomed", doomed);
        debt.classList.toggle("calling", call !== undefined && call <= CALL_WARNING_SECONDS);
        // The bar is the debt as a share of what the hero carries, and behind
        // it, fainter, where the next call will put it.
        const share = (amount: bigint) =>
          `${Math.round(Math.min(1, Number(amount) / Number(session.carried())) * 100)}%`;
        bar.style.width = share(owes);
        afterCall.style.width = share(atCall);
      }
      // Nobody deals with a hero who is out.
      if (out) [pact, trade, exit].forEach((panel) => present(panel, false));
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
    // The panel stays while the room that was chosen in it is opened: the
    // wait is told there, and whoever calls it off in their wallet can
    // choose again at once.
    if (session.stage !== "entering") opening = false;
    present(descend, at === "gate" && (free || opening));
    descend.classList.toggle("opening", opening);
    present(ledger, at === "usurer");
    if (present(stall, at === "merchant")) showShelf();
    showWardrobe(!inRun && session.canChoose());
    if (!inRun) stakeLine();
    // Once a run has gone down with an arm, the rule is known.
    else if (session.arm() && !armWarned()) localStorage.setItem(ARM_WARNED_KEY, "1");
    if (!inRun) {
      [pact, trade, exit].forEach((panel) => present(panel, false));
      const [over, waiting] = [session.stage === "over", session.stage === "waiting"];
      if (over && session.paid && !escaped) {
        escaped = true;
        localStorage.setItem(ESCAPED_KEY, "1");
      }
      door.hidden = !waiting;
      start.hidden = !session.canStart();
      // What to do next: whoever has nothing in the bag is sent to the Merchant first.
      const stocked = session.bag.potions.some(Boolean) || session.bag.wares.some(Boolean);
      const wayDown = !town.ready
        ? "The square is coming into view…"
        : stocked
          ? "You are stocked up. Take the gate at the top of the square."
          : "Buy supplies at the Merchant, then take the gate at the top.";
      // A run that is over is told as a story. Only one that never got down is a line here.
      const word =
        over && !storied
          ? calledOff(session)
          : waiting && !session.note
            ? atTheDoor(session)
            : session.note ||
              (talking ? said(talking) : at ? said(PAGES[at]?.says) : free ? wayDown : "");
      // Whoever has taken a seat goes down as the debtor they took it with.
      before.style.visibility = after.style.visibility = free ? "" : "hidden";
      // The way down has a screen of its own.
      note.hidden = word === "" || session.goingDown();
      // A wait turns a coin, and says so when it is the wallet's own window that is waited for.
      const busy = word.includes("…");
      note.classList.toggle("busy", busy);
      const action = talking || (at && PAGES[at]?.act);
      act.hidden = !action;
      if (action) write(act, action);
      write(note, busy && session.confirming() ? CONFIRM : word);
      const held = session.pocket;
      purseOnSquare.hidden = held === undefined;
      if (held !== undefined) {
        // A purse too thin for a run is no fault: the gate fills it, and the bar says so before a guest wonders.
        const topped = held < FAUCET_FLOOR ? ` · refill ${coins(FAUCET_HELLER)}` : "";
        write(purseSum, `${coins(held)} HELLER${topped}`);
      }
      write(
        pocket,
        `${held === undefined ? "" : `You have ${coins(held)} HELLER. `}Whoever has less than ${coins(FAUCET_FLOOR)} is topped up to ${coins(FAUCET_HELLER)} on the way down.`,
      );
      showContract();
      write(terms, contract(session));
      const standing = session.standings?.[session.chosen];
      const left = standing ? owing(standing) : 0n;
      repay.hidden = !free || !standing?.opened || left === 0n;
      const share = standing?.debt ? Number((standing.repaid * 100n) / standing.debt) : 0;
      paidOff.style.width = `${Math.min(share, 100)}%`;
      paidOff.parentElement!.ariaLabel = `${share}% paid off`;
      repayments.forEach(({ button, amount }) => {
        const sum = amount === undefined || amount > left ? left : amount;
        button.disabled = (held ?? 0n) < sum;
        // A button that cannot be pressed says why: the whole debt is more than the wallet holds.
        button.title = button.disabled ? `You have ${coins(held ?? 0n)} HELLER.` : "";
        if (amount === undefined) {
          write(button, button.disabled ? `All ${coins(left)}: too much` : "Pay it all");
        }
      });
      ticket.hidden = !session.ticket;
      if (session.ticket) {
        const { name, file, does, rarity } = GEAR[session.ticket.gear];
        const path = `/assets/tickets/${file}.png`;
        if (!ticketPicture.src.endsWith(path)) ticketPicture.src = path;
        ticketPicture.parentElement!.dataset.rarity = rarity;
        write(ticketName, `Carried out: ${name}.`);
        write(ticketDoes, does);
        ticketLink.href = explorer(session.ticket.mint);
      }
    }
  };
  // One frame that fails must not be the last: the run goes on under the bar.
  const draw = () => {
    try {
      drawAll();
    } catch (error) {
      console.error(error);
    }
    requestAnimationFrame(draw);
  };
  draw();
  return pick;
}
