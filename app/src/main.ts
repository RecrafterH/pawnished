import Phaser from "phaser";
import { isAddress } from "@solana/kit";
import { Heller } from "./chain/heller";
import { Session, type Memory } from "./chain/session";
import { Sponsor } from "./chain/sponsor";
import { floorOf } from "./game/floors";
import { Play } from "./game/play";
import { showHud } from "./hud";
import { playerWallet } from "./wallet";

const RUN_KEY = "pawnbound.run";
const memory: Memory = {
  get: () => {
    const kept = localStorage.getItem(RUN_KEY);
    return kept && isAddress(kept) ? kept : null;
  },
  set: (run) => (run ? localStorage.setItem(RUN_KEY, run) : localStorage.removeItem(RUN_KEY)),
};

try {
  const [wallet, sponsor, heller] = await Promise.all([
    playerWallet(),
    Sponsor.find("/payer"),
    Heller.find(),
  ]);
  const session = new Session(wallet, sponsor, heller, memory, floorOf);
  const game = new Phaser.Game({
    type: Phaser.AUTO,
    parent: "game",
    backgroundColor: "#0e1a1f",
    scale: { mode: Phaser.Scale.RESIZE },
    render: { pixelArt: true },
    scene: new Play(session),
  });
  showHud(session, () => {
    if (game.cache.audio.exists("ui_confirm")) game.sound.play("ui_confirm");
  });
  // An invitation to a room comes as a link, and counts once.
  const link = new URL(location.href);
  const invited = link.searchParams.get("room");
  link.searchParams.delete("room");
  history.replaceState(null, "", link);
  void session.resume(invited && isAddress(invited) ? invited : undefined);
} catch (error) {
  console.error(error);
  const reason = error instanceof Error ? error.message : String(error);
  document.getElementById("note")!.textContent = `The game could not start. ${reason}`;
}
