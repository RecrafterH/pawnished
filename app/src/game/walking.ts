import Phaser from "phaser";
import { Direction } from "../generated";
import { soundFiles } from "../sound";

const KEYS: [Direction, string[]][] = [
  [Direction.Up, ["UP", "W"]],
  [Direction.Right, ["RIGHT", "D"]],
  [Direction.Down, ["DOWN", "S"]],
  [Direction.Left, ["LEFT", "A"]],
];

/** How long a key pressed while the hero is busy still counts, in milliseconds. */
export const KEPT_MS = 250;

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
  for (const take of STEPS.takes) loader.audio(take, soundFiles(take));
}

/** The keys a hero is walked with in a scene, and the sound of their boots. */
export class Walking {
  private readonly keys: { direction: Direction; keys: Phaser.Input.Keyboard.Key[] }[];
  private stepAt = 0;
  private take = 0;
  /** When the newest key press seen was made. */
  private pressedAt = 0;
  /**
   * The direction of that press, until a step is taken. A tap can be over
   * before the hero is free to step, or between two frames, and it still
   * asked for a step.
   */
  private tapped?: Direction;

  constructor(private readonly scene: Phaser.Scene) {
    const keyboard = scene.input.keyboard!;
    this.keys = KEYS.map(([direction, names]) => ({
      direction,
      keys: names.map((name) => keyboard.addKey(name)),
    }));
  }

  /** The direction pressed last among those held down or just tapped. */
  held(): Direction | undefined {
    let latest: { direction: Direction; at: number } | undefined;
    const newer = (direction: Direction, at: number) => {
      if (at > (latest?.at ?? 0)) latest = { direction, at };
    };
    for (const { direction, keys } of this.keys) {
      for (const key of keys) {
        if (key.timeDown > this.pressedAt) {
          [this.pressedAt, this.tapped] = [key.timeDown, direction];
        }
        if (key.isDown) newer(direction, key.timeDown);
      }
    }
    const { tapped, pressedAt } = this;
    if (tapped !== undefined && performance.now() - pressedAt < KEPT_MS) newer(tapped, pressedAt);
    return latest?.direction;
  }

  /** Takes note of a step: it uses up the tap, and the boots are heard unless they only just were. */
  stepped(): void {
    this.tapped = undefined;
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
