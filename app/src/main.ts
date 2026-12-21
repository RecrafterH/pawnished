import Phaser from "phaser";
import { isAddress } from "@solana/kit";
import { nearestRegion, PAYER } from "./chain/endpoints";
import { inWords } from "./chain/errors";
import { Heller } from "./chain/heller";
import { Session, type Kept, type Memory } from "./chain/session";
import { Sponsor } from "./chain/sponsor";
import { floorOf } from "./game/floors";
import { Play } from "./game/play";
import { Town } from "./game/town";
import { showHud } from "./hud";
import { showLoading } from "./loading";
import { showExchange } from "./exchange";
import { BEEN_KEY, showBook, showHow, showRules, showTitle } from "./pages";
import { askToSignIn, showAccount } from "./account";
import { showDebtorCards } from "./debtors";
import { showTouchKeys } from "./touch";
import { signedIn } from "./signin";
import { pageKey, reconnect } from "./wallet";

/** The page is laid out for a window of this size, and grows with a larger one. */
const LAID_OUT = { width: 1280, height: 720 };
const fit = () => {
  const scale = Math.min(innerWidth / LAID_OUT.width, innerHeight / LAID_OUT.height);
  document.documentElement.style.setProperty("--ui", String(Math.max(1, scale)));
};
fit();
addEventListener("resize", fit);

/** The pages that cover the whole square when they are open. */
const COVERING = ["exchange", "book", "rules", "cast"];

const RUN_KEY = "pawnished.run";
const memory: Memory = {
  get: () => {
    try {
      const { run, owner } = JSON.parse(localStorage.getItem(RUN_KEY) ?? "{}") as Partial<Kept>;
      return run && owner && isAddress(run) && isAddress(owner) ? { run, owner } : null;
    } catch {
      return null;
    }
  },
  set: (kept) =>
    kept ? localStorage.setItem(RUN_KEY, JSON.stringify(kept)) : localStorage.removeItem(RUN_KEY),
};

// An invitation to a room comes as a link, and counts once.
const link = new URL(location.href);
const invited = link.searchParams.get("room");
// Whoever comes from the project page has chosen there already: to play, or to sign in first.
const [chose, signsIn] = [link.searchParams.has("start"), link.searchParams.has("signin")];
// Or to read the rules first, which are there before the game is.
const numbers = showRules();
if (link.searchParams.has("rules")) numbers();
for (const used of ["room", "start", "signin", "rules"]) link.searchParams.delete(used);
history.replaceState(null, "", link);
// They go straight on, and so does whoever comes back to a run or by an
// invitation, or has been through the title in this browser before.
if (chose || signsIn) localStorage.setItem(BEEN_KEY, "1");
const known = localStorage.getItem(BEEN_KEY) !== null;
const title = invited || memory.get() || known ? undefined : showTitle();
// Nobody is shown an empty screen, nor the square before the page knows
// where their run has got to.
const loading = showLoading(memory.get() !== null);

try {
  const sponsor = Sponsor.of(PAYER);
  // Whoever signed in last time plays for that wallet again, and so does
  // whoever brought a wallet of their own.
  const [key, heller, wallet] = await Promise.all([
    pageKey(),
    Heller.find(),
    signedIn().then((signed) => signed?.wallet ?? reconnect()),
  ]);
  const session = new Session(key, sponsor, heller, memory, floorOf);
  // Measured while the player looks around, so that the first way down does not wait for it.
  void nearestRegion();
  if (wallet) await session.use(wallet);
  const [town, play] = [new Town(session), new Play(session)];
  const game = new Phaser.Game({
    type: Phaser.AUTO,
    parent: "game",
    backgroundColor: "#0e1a1f",
    scale: { mode: Phaser.Scale.RESIZE },
    render: { pixelArt: true },
    // A step slides on the game's clock and the next is allowed on the real
    // one. Smoothed frame times drift from it on browsers that draw unevenly,
    // and the hero would stop for a frame between two tiles.
    fps: { smoothStep: false },
    // The game's page sits under /play, and its art at the top of the site.
    loader: { baseURL: "/" },
    scene: [town, play],
  });
  const pick = showHud(session, town, () => {
    if (game.cache.audio.exists("ui_confirm")) game.sound.play("ui_confirm");
  });
  showAccount(session);
  if (signsIn) askToSignIn();
  showDebtorCards(session, pick);
  showBook(session);
  // How a run works is shown once to whoever first stands on the square with nothing over it.
  const clear = () =>
    session.stage === "idle" &&
    ["title", "loading", "rules", "account"].every((page) => document.getElementById(page)!.hidden);
  showHow(clear, numbers);
  showTouchKeys();
  showExchange(session);
  void session.resume(invited && isAddress(invited) ? invited : undefined);
  const covering = COVERING.map((id) => document.getElementById(id)!);
  setInterval(() => {
    // A page over the whole square leaves nothing of it to see, so the square
    // is not drawn meanwhile and the page has the machine to itself. Never
    // during a run: that goes on below whatever is open.
    const covered = !session.inRun() && covering.some((page) => !page.hidden);
    if (covered && game.loop.running) game.loop.sleep();
    if (!covered && !game.loop.running) {
      // The time asleep is not played out in one step.
      game.loop.resetDelta();
      game.loop.wake();
    }
    loading.tell(session);
    // The way down is waited out on the same screen, until the hero stands on the map.
    if (session.goingDown() || (session.inRun() && !play.entered)) return loading.descend();
    const drawn = town.sys.settings.status >= Phaser.Scenes.RUNNING;
    if (drawn && session.stage !== "entering") loading.lift();
  }, 50);
} catch (error) {
  console.error(error);
  if (title) title.hidden = true;
  loading.lift();
  document.getElementById("note")!.textContent = `The game could not start. ${inWords(error)}`;
}
