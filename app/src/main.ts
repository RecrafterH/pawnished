import Phaser from "phaser";
import { isAddress } from "@solana/kit";
import { nearestRegion } from "./chain/endpoints";
import { Heller } from "./chain/heller";
import { Session, type Kept, type Memory } from "./chain/session";
import { Sponsor } from "./chain/sponsor";
import { floorOf } from "./game/floors";
import { Play } from "./game/play";
import { Town } from "./game/town";
import { showHud } from "./hud";
import { showBook, showTitle } from "./pages";
import { pageKey, reconnect } from "./wallet";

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
link.searchParams.delete("room");
history.replaceState(null, "", link);
// Whoever comes back to a run, or by an invitation, goes straight on.
const title = invited || memory.get() ? undefined : showTitle();

try {
  const [key, sponsor, heller, wallet] = await Promise.all([
    pageKey(),
    Sponsor.find("/payer"),
    Heller.find(),
    reconnect(),
  ]);
  const session = new Session(key, sponsor, heller, memory, floorOf);
  // Measured while the player looks around, so that the first way down does not wait for it.
  void nearestRegion();
  if (wallet) await session.use(wallet);
  const town = new Town(session);
  const game = new Phaser.Game({
    type: Phaser.AUTO,
    parent: "game",
    backgroundColor: "#0e1a1f",
    scale: { mode: Phaser.Scale.RESIZE },
    render: { pixelArt: true },
    scene: [town, new Play(session)],
  });
  showHud(session, town, () => {
    if (game.cache.audio.exists("ui_confirm")) game.sound.play("ui_confirm");
  });
  showBook(session);
  void session.resume(invited && isAddress(invited) ? invited : undefined);
} catch (error) {
  console.error(error);
  if (title) title.hidden = true;
  const reason = error instanceof Error ? error.message : String(error);
  document.getElementById("note")!.textContent = `The game could not start. ${reason}`;
}
