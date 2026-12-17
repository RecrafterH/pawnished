import Phaser from "phaser";
import { isSome } from "@solana/kit";
import type { Session, Stage } from "../chain/session";
import {
  Direction,
  RoomSize,
  SLOTS_PER_SECOND,
  STEP_SLOTS,
  TICK_SLOTS,
  USURER_STEP_TICKS,
} from "../generated";
import {
  animateActors,
  HeroActor,
  loadActors,
  RivalActor,
  SlimeActor,
  type SlimeEvent,
} from "./actors";
import { Dungeon, GATE_LIT, TILE } from "./dungeon";
import { ahead } from "./floor";
import { animateUsurer, Collector, loadUsurer, Usurer } from "./usurer";

const STEP_MS = (Number(STEP_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);
const TICK_MS = (Number(TICK_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);

/** How long the camera stays on a hero who is out before it goes with someone else. */
const LINGER_MS = 2000;

/** The art is made for a screen this high and is only ever scaled in whole steps. */
const NATIVE_HEIGHT = 270;
const MUSIC = { key: "music_old_mint_loop", volume: 0.35, fadeMs: 1500 };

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

const SOUNDS = [
  ...STEPS.takes,
  "swing_sword",
  "sword_hit",
  "hero_hit",
  "monster_death",
  "death",
  "windup_pounce",
  "coin_pickup",
  "extraction",
  "ui_confirm",
  "usurer_whisper",
  "pact_signed",
  "merchant_sale",
  "gate_open",
  "call_in_alarm",
  "usurer_laugh",
  "chase_caught",
  "chase_escaped",
  MUSIC.key,
];
/** One-shot effects: a row of square frames each. */
const EFFECTS = {
  slash: { file: "fx/slash_48.png", size: 48, ms: 160 },
  hit: { file: "fx/hit_32.png", size: 32, ms: 250 },
  coins: { file: "fx/coin_burst_64.png", size: 64, ms: 480 },
};
const SLIME_SOUNDS: Record<SlimeEvent, string> = {
  windup: "windup_pounce",
  hit: "sword_hit",
  death: "monster_death",
};

const KEYS: [Direction, string[]][] = [
  [Direction.Up, ["UP", "W"]],
  [Direction.Right, ["RIGHT", "D"]],
  [Direction.Down, ["DOWN", "S"]],
  [Direction.Left, ["LEFT", "A"]],
];
const TURN = {
  [Direction.Right]: 0,
  [Direction.Down]: 90,
  [Direction.Left]: 180,
  [Direction.Up]: 270,
};

/** The run as the player sees and hears it. Everything shown comes from the session. */
export class Play extends Phaser.Scene {
  private room?: RoomSize;
  private dungeon?: Dungeon;
  private hero?: HeroActor;
  private rivals = new Map<number, RivalActor>();
  private outSince?: number;
  private watched?: RivalActor;
  private slimes: SlimeActor[] = [];
  private usurers: Usurer[] = [];
  private atStall = false;
  private borrowed = 0n;
  private dust = 0n;
  private thrown = 0n;
  private collector?: Collector;
  private hunted = false;
  private gateOpen = false;
  private debt = 0n;
  private left = false;
  private stepAt = 0;
  private take = 0;
  private walk: { direction: Direction; keys: Phaser.Input.Keyboard.Key[] }[] = [];
  private strike: Phaser.Input.Keyboard.Key[] = [];
  private music?: Phaser.Sound.BaseSound;
  private health = 0;
  private stage: Stage = "idle";

  constructor(private readonly session: Session) {
    super("play");
  }

  preload(): void {
    loadActors(this.load);
    loadUsurer(this.load);
    for (const [key, { file, size }] of Object.entries(EFFECTS)) {
      this.load.spritesheet(key, `assets/${file}`, { frameWidth: size, frameHeight: size });
    }
    for (const key of SOUNDS) this.load.audio(key, `assets/sound/${key}.ogg`);
  }

  create(): void {
    animateActors(this.anims);
    animateUsurer(this.anims);
    this.collector = new Collector(this);
    for (const [key, { ms }] of Object.entries(EFFECTS)) {
      this.anims.create({ key, frames: this.anims.generateFrameNumbers(key), duration: ms });
    }

    const keyboard = this.input.keyboard!;
    this.walk = KEYS.map(([direction, names]) => ({
      direction,
      keys: names.map((name) => keyboard.addKey(name)),
    }));
    this.strike = ["SPACE", "J"].map((name) => keyboard.addKey(name));

    this.cameras.main.setRoundPixels(true);
    this.scale.on(Phaser.Scale.Events.RESIZE, this.fit, this);
    this.fit();
  }

  update(time: number): void {
    const { session } = this;
    if (session.stage !== this.stage) {
      // A new run: the figures of the last one go.
      if (session.stage === "entering") this.clear();
      this.stage = session.stage;
    }
    if (session.room !== undefined && session.room !== this.room) this.build(session.room);
    if (!this.dungeon || !["playing", "leaving", "over"].includes(session.stage)) return;
    if (!this.hero) {
      if (session.stage !== "playing") return;
      this.enter();
    }
    this.dungeon.update(time);
    if (session.stage === "playing") this.command();
    else this.quiet();

    this.hero!.update(session.hero.x, session.hero.y, session.facing, STEP_MS);
    const health = session.health();
    if (health < this.health) {
      this.cameras.main.shake(120, 0.004);
      this.hero!.hurt();
      this.sound.play(health > 0 ? "hero_hit" : "death");
      if (health === 0) this.hero!.fall();
    }
    this.health = health;
    this.deal();
    this.gate();
    this.chase();
    for (const rival of session.rivals()) {
      const health = session.healthOf(rival);
      let actor = this.rivals.get(rival.seat);
      if (!actor) this.rivals.set(rival.seat, (actor = new RivalActor(this, rival, health)));
      const event = actor.see(rival, health, STEP_MS);
      if (!event) continue;
      this.effect("hit", rival.x, rival.y);
      // Whoever stands close hears them take it.
      const { x, y } = session.hero;
      if (Math.abs(rival.x - x) + Math.abs(rival.y - y) <= 2) this.sound.play("hero_hit");
      // Struck down by us: their coins change hands.
      if (event === "fell" && session.slayerOf(rival) === session.player?.seat) {
        this.effect("coins", rival.x, rival.y);
        this.sound.play("coin_pickup", { delay: 0.15 });
      }
    }
    this.watch(time);

    session.monsters?.list.forEach((monster, index) => {
      const slime = (this.slimes[index] ??= new SlimeActor(this, monster));
      const event = slime.update(monster, TICK_MS);
      if (!event) return;
      this.sound.play(SLIME_SOUNDS[event]);
      if (event === "hit") this.effect("hit", monster.x, monster.y);
      if (event === "death") {
        this.effect("coins", monster.x, monster.y);
        this.sound.play("coin_pickup", { delay: 0.15 });
      }
    });
  }

  /** Whole steps of zoom only, or the pixels turn to mush. */
  private fit(): void {
    this.cameras.main.setZoom(Math.max(2, Math.round(this.scale.height / NATIVE_HEIGHT)));
  }

  /** Loads and lays out the dungeon for a room; the old one goes. */
  private build(room: RoomSize): void {
    this.room = room;
    this.clear();
    this.dungeon?.destroy();
    this.dungeon = undefined;
    this.usurers.forEach((usurer) => usurer.destroy());
    this.usurers = [];
    Dungeon.load(this, room).then(
      (dungeon) => {
        // The room may have changed again while this one was loading.
        if (this.room !== room) return dungeon.destroy();
        this.dungeon = dungeon;
        this.usurers = dungeon.stalls.map((stall) => new Usurer(this, stall));
        this.cameras.main.setBounds(0, 0, dungeon.width, dungeon.height);
      },
      (error) => console.error(error),
    );
  }

  /** Puts the hero on the map as a run begins. The slimes follow with the first look at them. */
  private enter(): void {
    const { hero } = this.session;
    this.hero = new HeroActor(this, hero.x, hero.y);
    this.health = this.session.health();
    // What happened before the page was reloaded is not played again.
    this.borrowed = this.session.player?.borrowed ?? 0n;
    this.dust = this.session.player?.dust ?? 0n;
    this.thrown = this.session.player?.thrown ?? 0n;
    this.debt = this.session.debt();
    this.left = !!this.session.player?.leftAtSlot;
    if (this.left) this.hero.hide();
    else if (this.health === 0) this.hero.fall();
    this.outSince = this.watched = undefined;
    this.hunted = false;
    this.gateOpen = this.session.gateOpensIn() === 0;
    this.dungeon!.showGate(this.gateOpen ? GATE_LIT : 0);
    this.cameras.main.startFollow(this.hero.sprite, true, 0.2, 0.2);
    this.cameras.main.centerOn(this.hero.sprite.x, this.hero.sprite.y);

    this.music ??= this.sound.add(MUSIC.key, { loop: true });
    this.tweens.killTweensOf(this.music);
    this.music.play({ volume: 0 });
    this.tweens.add({ targets: this.music, volume: MUSIC.volume, duration: MUSIC.fadeMs });
  }

  /**
   * The Usurer leans in when the hero comes to a stall, and a signed loan
   * and a sale to the Merchant are heard and seen.
   */
  private deal(): void {
    const { session } = this;
    const atStall = session.atStall();
    if (atStall !== this.atStall) {
      this.atStall = atStall;
      this.usurers.forEach((usurer) => usurer.offer(atStall));
      if (atStall && session.offers().length > 0) this.sound.play("usurer_whisper");
    }
    const borrowed = session.player?.borrowed ?? 0n;
    if (borrowed > this.borrowed) {
      this.sound.play("pact_signed");
      this.effect("coins", session.hero.x, session.hero.y);
    }
    this.borrowed = borrowed;
    // A pouch emptied while the hero is still inside was sold to the Merchant.
    const dust = session.player?.dust ?? 0n;
    if (dust < this.dust && !session.player?.leftAtSlot) {
      this.sound.play("merchant_sale");
      this.effect("coins", session.hero.x, session.hero.y);
    }
    this.dust = dust;
  }

  /** The gate rises when it opens, a called-in debt is heard, and whoever pays walks out. */
  private gate(): void {
    const { session, dungeon } = this;
    if (!this.gateOpen && session.gateOpensIn() === 0) {
      this.gateOpen = true;
      this.sound.play("gate_open");
      this.tweens.addCounter({
        from: 0,
        to: GATE_LIT,
        duration: 600,
        onUpdate: (tween) => dungeon!.showGate(Math.floor(tween.getValue() ?? 0)),
      });
    }
    const debt = session.debt();
    if (this.debt > 0n && debt >= 2n * this.debt) {
      this.sound.play("call_in_alarm");
      this.cameras.main.flash(250, 154, 107, 255);
    }
    this.debt = debt;
    if (!this.left && session.player?.leftAtSlot) {
      this.left = true;
      this.hero!.hide();
      this.sound.play("extraction");
    }
  }

  /** The Usurer comes out for whoever is over the line, and goes when he has them or lost them. */
  private chase(): void {
    const { session } = this;
    const usurer = session.monsters?.usurer;
    if (usurer && isSome(usurer.prey)) this.collector!.follow(usurer, USURER_STEP_TICKS * TICK_MS);
    else this.collector!.leave(session.seized());

    // Coins thrown in his way land a tile from the hero, on the side he comes from.
    const thrown = session.player?.thrown ?? 0n;
    if (thrown > this.thrown && usurer) {
      const { x, y } = session.hero;
      const [dx, dy] = [usurer.x - x, usurer.y - y];
      const wide = Math.abs(dx) >= Math.abs(dy);
      this.effect("coins", x + (wide ? Math.sign(dx) : 0), y + (wide ? 0 : Math.sign(dy)));
      this.sound.play("coin_pickup");
    }
    this.thrown = thrown;

    const hunted = session.hunted();
    if (hunted === this.hunted) return;
    this.hunted = hunted;
    if (hunted) this.sound.play("usurer_laugh");
    else if (session.seized()) this.sound.play("chase_caught");
    else if (session.health() > 0 && !session.player?.leftAtSlot) this.sound.play("chase_escaped");
  }

  /** Once our hero is out, the camera goes with the first of the others who is still inside. */
  private watch(time: number): void {
    const { session } = this;
    if (!session.isWatching()) return;
    this.outSince ??= time;
    if (time - this.outSince < LINGER_MS) return;
    const inside = session.rivals().find((rival) => session.isInside(rival));
    const rival = inside && this.rivals.get(inside.seat);
    if (!rival || rival === this.watched) return;
    this.watched = rival;
    this.cameras.main.startFollow(rival.sprite, true, 0.2, 0.2);
  }

  /** Takes the figures of the last run off the map. */
  private clear(): void {
    this.hero?.destroy();
    this.hero = undefined;
    this.rivals.forEach((rival) => rival.destroy());
    this.rivals.clear();
    this.slimes.forEach((slime) => slime.destroy());
    this.slimes = [];
  }

  /** Lets the music go once the run is over. */
  private quiet(): void {
    const { music } = this;
    if (!music?.isPlaying || this.tweens.isTweening(music)) return;
    this.tweens.add({
      targets: music,
      volume: 0,
      duration: MUSIC.fadeMs,
      onComplete: () => music.stop(),
    });
  }

  /** Turns the keys held into steps and swings. */
  private command(): void {
    const { session } = this;
    if (this.strike.some((key) => Phaser.Input.Keyboard.JustDown(key))) {
      const swing = session.swing();
      if (swing) {
        this.hero!.swing();
        this.sound.play("swing_sword");
        const { x, y } = ahead(session.hero.x, session.hero.y, session.facing);
        if (swing === "struck") this.effect("slash", x, y).setAngle(TURN[session.facing]);
      }
    }
    const direction = this.heldDirection();
    if (direction !== undefined && session.step(direction)) this.footstep();
  }

  private footstep(): void {
    if (this.time.now < this.stepAt) return;
    this.stepAt = this.time.now + STEPS.everyMs;
    // Any take but the last one.
    this.take = (this.take + Phaser.Math.Between(1, STEPS.takes.length - 1)) % STEPS.takes.length;
    this.sound.play(STEPS.takes[this.take], {
      detune: Phaser.Math.Between(-STEPS.detune, STEPS.detune),
      volume: Phaser.Math.FloatBetween(STEPS.volume.from, STEPS.volume.to),
    });
  }

  /** The direction key pressed last among those held down. */
  private heldDirection(): Direction | undefined {
    let latest: { direction: Direction; since: number } | undefined;
    for (const { direction, keys } of this.walk) {
      for (const key of keys) {
        if (key.isDown && key.timeDown > (latest?.since ?? 0)) {
          latest = { direction, since: key.timeDown };
        }
      }
    }
    return latest?.direction;
  }

  /** Plays a one-shot effect over a tile. */
  private effect(key: keyof typeof EFFECTS, x: number, y: number): Phaser.GameObjects.Sprite {
    const sprite = this.add.sprite(x * TILE + TILE / 2, y * TILE + TILE / 2, key);
    sprite.setDepth((y + 2) * TILE).play(key);
    return sprite.once(Phaser.Animations.Events.ANIMATION_COMPLETE, () => sprite.destroy());
  }
}
