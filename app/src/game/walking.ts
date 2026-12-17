import Phaser from "phaser";
import { Direction } from "../generated";

const KEYS: [Direction, string[]][] = [
  [Direction.Up, ["UP", "W"]],
  [Direction.Right, ["RIGHT", "D"]],
  [Direction.Down, ["DOWN", "S"]],
  [Direction.Left, ["LEFT", "A"]],
];

/**
 * Four takes of a boot on stone. A step on every tile would be a drum roll,
 * so they are spaced out, and no two in a row sound the same.
 */
const STEPS = {
  takes: ["footstep_1", "footstep_2", "footstep_3", "footstep_4"],
  everyMs: 240,
  detune: 68,
  volume: { from: 0.84, to: 1.19 },
};

export function loadWalking(loader: Phaser.Loader.LoaderPlugin): void {
  for (const take of STEPS.takes) loader.audio(take, `assets/sound/${take}.ogg`);
}

/** The keys a hero is walked with in a scene, and the sound of their boots. */
export class Walking {
  private readonly keys: { direction: Direction; keys: Phaser.Input.Keyboard.Key[] }[];
  private stepAt = 0;
  private take = 0;

  constructor(private readonly scene: Phaser.Scene) {
    const keyboard = scene.input.keyboard!;
    this.keys = KEYS.map(([direction, names]) => ({
      direction,
      keys: names.map((name) => keyboard.addKey(name)),
    }));
  }

  /** The direction key pressed last among those held down. */
  held(): Direction | undefined {
    let latest: { direction: Direction; since: number } | undefined;
    for (const { direction, keys } of this.keys) {
      for (const key of keys) {
        if (key.isDown && key.timeDown > (latest?.since ?? 0)) {
          latest = { direction, since: key.timeDown };
        }
      }
    }
    return latest?.direction;
  }

  /** Sounds a step, unless the last one was only just heard. */
  footstep(): void {
    const { scene } = this;
    if (scene.time.now < this.stepAt) return;
    this.stepAt = scene.time.now + STEPS.everyMs;
    // Any take but the last one.
    this.take = (this.take + Phaser.Math.Between(1, STEPS.takes.length - 1)) % STEPS.takes.length;
    scene.sound.play(STEPS.takes[this.take], {
      detune: Phaser.Math.Between(-STEPS.detune, STEPS.detune),
      volume: Phaser.Math.FloatBetween(STEPS.volume.from, STEPS.volume.to),
    });
  }
}
