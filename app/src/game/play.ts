import Phaser from "phaser";
import { isSome } from "@solana/kit";
import { coins } from "../chain/heller";
import { DUNGEONS, type Drawn } from "../chain/lobbies";
import { GOODS, pieces } from "../chain/market";
import { covers, isMaster, type Cast, type Session } from "../chain/session";
import {
  Direction,
  Dungeon as Place,
  Gear,
  Good,
  Ware,
  Hero,
  HOOK_REACH,
  Kind,
  MAX_HOUNDS,
  Potion,
  THORNLING_REACH,
  SLOTS_PER_SECOND,
  STEP_SLOTS,
  TICK_SLOTS,
  USURER_STEP_TICKS,
  type Monster,
} from "../generated";
import {
  botOf,
  Bystander,
  HeroActor,
  RivalActor,
  MonsterActor,
  RING,
  ROWS,
  sleepingMaster,
  type MonsterEvent,
} from "./actors";
import { GEAR } from "../chain/gear";
import { danger, ray } from "./danger";
import {
  Dungeon,
  fitCamera,
  GATE_LIT,
  LIGHT_DEPTH,
  MERCHANT_STALL,
  RUN_HEIGHT,
  TILE,
} from "./dungeon";
import { Collector, Usurer } from "./usurer";
import { Pointer, POINTS } from "./pointer";
import { KEPT_MS, Walking } from "./walking";
import { soundFiles } from "../sound";

/** How long the moon's light lies at the edges of the screen as it rises. */
const MOONRISE_MS = 1_400;
const STEP_MS = (Number(STEP_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);
const TICK_MS = (Number(TICK_SLOTS) * 1000) / Number(SLOTS_PER_SECOND);
/** How quickly a hero is back on their tile after walking into a monster. */
const SHOVE_MS = 80;
/** What is on a hero's head, or wrong with them, is written over it in the colour of danger. */
const ALARM = "#ff5c5c";

/** How long the camera stays on a hero who is out before it goes with someone else. */
const LINGER_MS = 2000;
/** A map that would not load is asked for again after this long. */
const MAP_AGAIN_MS = 2000;

/** Each dungeon has its own loop, named after its maps. */
const MUSIC = {
  loops: Object.values(DUNGEONS).map(({ files }) => files),
  volume: 0.35,
  fadeMs: 1500,
  // Once the gate is open it is a little louder and a little faster, and
  // more so once the hounds are out.
  urged: { volume: 0.5, rate: 1.06 },
  hunted: { volume: 0.6, rate: 1.14 },
};
const loopOf = (map: Drawn) => MUSIC.loops.find((place) => map.name.startsWith(place))!;

/** A slime waking is heard all run long, so it is quiet, never twice the same, and only from near by. */
const WAKES = {
  takes: ["slime_wakes_1", "slime_wakes_2", "slime_wakes_3"],
  detune: 100,
  within: 8,
};

const SOUNDS = [
  "errand_handed",
  "errand_open",
  "swing_sword",
  "swing_spear",
  "crossbow_fire",
  "swing_hammer",
  "sword_hit",
  "hero_hit",
  "monster_death",
  "death",
  "windup_pounce",
  "windup_slam",
  "pinchbat_steal",
  "coin_pickup",
  "extraction",
  "ui_confirm",
  "usurer_whisper",
  "pact_signed",
  "merchant_sale",
  "gate_open",
  "gate_countdown_1",
  "gate_countdown_2",
  "gate_countdown_3",
  "gate_countdown_4",
  "gate_countdown_5",
  "call_in_alarm",
  "usurer_laugh",
  "chase_caught",
  "chase_escaped",
  "essence_pickup",
  "potion_brew",
  "potion_haste",
  "potion_strength",
  "heart_pickup",
  "hoarder_wakes",
  "mintmaster_wakes",
  "alpha_howl",
  "windup_breath",
  "chest_open",
  "rare_find_rare",
  "rare_find_epic",
  "rare_find_gold",
  "hound_growl",
  "hellhound_howl",
  "seal_press",
  "hammer_slam",
  "lash_crack",
  "blade_cut",
  "hellhound_bite",
  "ability_garrick",
  "ability_wren",
  "ability_oswin",
  "ability_brannoc",
  "ability_sylvae",
  "ability_kestrel",
  "ability_pell",
  "ability_mags",
  ...WAKES.takes,
  ...MUSIC.loops.map((place) => `music_${place}_loop`),
];
/**
 * One-shot effects: a row of frames each, square unless they say how wide.
 * One that turns has a row for each way a hero can face.
 */
type Effect = { file: string; size: number; wide?: number; ms: number; turns?: true };
const EFFECTS = {
  slash: { file: "fx/slash_48.png", size: 48, ms: 160 },
  mallet: { file: "fx/mags_impact_48.png", size: 48, ms: 300 },
  backstab: { file: "fx/kestrel_backstab_32.png", size: 32, ms: 240 },
  cleave: { file: "fx/brannoc_axe_cleave_96.png", size: 96, ms: 280 },
  glaive: { file: "fx/sylvae_glaive_thrust_96x32.png", size: 32, wide: 96, ms: 280 },
  crook: { file: "fx/pell_crook_flick_96x32.png", size: 32, wide: 96, ms: 135 },
  vial: { file: "fx/oswin_vial_16.png", size: 16, ms: 180 },
  splash: { file: "fx/oswin_splash_32.png", size: 32, ms: 240 },
  hit: { file: "fx/hit_32.png", size: 32, ms: 250 },
  puff: { file: "fx/dust_puff_32.png", size: 32, ms: 260 },
  bolt: { file: "fx/crossbow_bolt_48x16.png", size: 16, wide: 48, ms: 140 },
  lash: { file: "fx/lash_crack_96x32.png", size: 32, wide: 96, ms: 240 },
  ember: { file: "fx/slash_ember_48.png", size: 48, ms: 160 },
  burst: { file: "gates/escape_burst_north.png", size: 96, ms: 480 },
  step_out: { file: "gates/step_out_48x96.png", size: 96, wide: 48, ms: 480 },
  press: { file: "props/landmark_coin_press_96_anim.png", size: 96, ms: 520 },
  coin_fall: { file: "fx/coin_fall_8x8.png", size: 8, ms: 280 },
  fissure: { file: "fx/crack_32.png", size: 32, ms: 400 },
  coins: { file: "fx/coin_burst_64.png", size: 64, ms: 480 },
  fragment_heal: { file: "fx/fragment_heal_burst_64.png", size: 64, ms: 480 },
  fragment_haste: { file: "fx/fragment_haste_burst_64.png", size: 64, ms: 480 },
  fragment_strength: { file: "fx/fragment_strength_burst_64.png", size: 64, ms: 480 },
  potion_heal: { file: "fx/potion_heal_64.png", size: 64, ms: 350 },
  potion_haste: { file: "fx/potion_haste_64.png", size: 64, ms: 350 },
  potion_strength: { file: "fx/potion_strength_64.png", size: 64, ms: 350 },
  heart: { file: "fx/heart_drop_24.png", size: 24, ms: 640 },
  fire: { file: "fx/burning_tile_32.png", size: 32, ms: 420 },
  heal: { file: "fx/heal_32.png", size: 32, ms: 320 },
  shockwave: { file: "fx/coin_shockwave_160.png", size: 160, ms: 420 },
  shield: { file: "fx/garrick_shield_64.png", size: 64, ms: 300, turns: true },
  dash: { file: "fx/wren_dash_64.png", size: 64, ms: 240, turns: true },
  frost: { file: "fx/oswin_frost_64.png", size: 64, ms: 320, turns: true },
  crack: { file: "fx/brannoc_crack_96x32.png", size: 32, wide: 96, ms: 360 },
  vine: { file: "fx/sylvae_vine_64.png", size: 64, ms: 420, turns: true },
  shadowstep: { file: "fx/kestrel_step_64.png", size: 64, ms: 360, turns: true },
  notes: { file: "fx/pell_notes_64.png", size: 64, ms: 480, turns: true },
  purse: { file: "fx/mags_purse_64.png", size: 64, ms: 480, turns: true },
} satisfies Record<string, Effect>;
type EffectKey = keyof typeof EFFECTS;
/** The potions a hero has drunk in this run, of all kinds. */
const drunk = (session: Session): number =>
  [...(session.player?.potions ?? [])].reduce((sum, of) => sum + of, 0);
/**
 * What a swing of each hero's weapon sounds and looks like. A weapon that
 * sweeps is drawn once from the hero's own tile outward, turned the way they
 * face. The others show on every tile they land on.
 */
const WEAPONS: Record<Hero, { sound: string; effect: EffectKey; sweeps?: boolean }> = {
  [Hero.Garrick]: { sound: "swing_sword", effect: "slash" },
  [Hero.Wren]: { sound: "swing_sword", effect: "slash" },
  // His vial flies first, and this is where it breaks.
  [Hero.Oswin]: { sound: "swing_spear", effect: "splash" },
  [Hero.Brannoc]: { sound: "swing_hammer", effect: "cleave", sweeps: true },
  [Hero.Sylvae]: { sound: "swing_spear", effect: "glaive", sweeps: true },
  [Hero.Kestrel]: { sound: "swing_sword", effect: "slash" },
  [Hero.Pell]: { sound: "swing_spear", effect: "crook", sweeps: true },
  [Hero.Mags]: { sound: "swing_hammer", effect: "mallet" },
};
/** What is seen and heard of each potion, in the program's order: healing, haste, strength. */
const POTIONS: { burst: EffectKey; drink: EffectKey; sound: string }[] = [
  { burst: "fragment_heal", drink: "potion_heal", sound: "potion_brew" },
  { burst: "fragment_haste", drink: "potion_haste", sound: "potion_haste" },
  { burst: "fragment_strength", drink: "potion_strength", sound: "potion_strength" },
];
/** A heart pops out of the monster and beats once, then flies to the hero in its last frames. */
const HEART = { fliesAfterMs: 400, flightMs: 240 };
/**
 * The hero's own glow: just enough that they are never lost in a dark
 * corner. Round and soft, the colour of bone, at its brightest an eighth
 * of full light, and gone two and a half tiles out. The room's lamps do
 * the lighting.
 */
const LANTERN = { key: "glow", tiles: 5, tint: 0xe8e0cf, alpha: 0.12 };

/** Draws the glow once: a falloff by the pixel, with no steps in it. */
function drawGlow(scene: Phaser.Scene): void {
  if (scene.textures.exists(LANTERN.key)) return;
  const size = LANTERN.tiles * TILE;
  const canvas = scene.textures.createCanvas(LANTERN.key, size, size)!;
  const fade = canvas.context.createRadialGradient(
    size / 2,
    size / 2,
    0,
    size / 2,
    size / 2,
    size / 2,
  );
  // Bright to a tile out, faint at two, nothing at two and a half.
  for (const [at, light] of [
    [0, 1],
    [0.4, 0.7],
    [0.8, 0.15],
    [1, 0],
  ]) {
    fade.addColorStop(at, `rgba(255, 255, 255, ${light})`);
  }
  canvas.context.fillStyle = fade;
  canvas.context.fillRect(0, 0, size, size);
  canvas.refresh();
}
const MONSTER_SOUNDS: Partial<Record<MonsterEvent, string>> = {
  windup: "windup_pounce",
  hit: "sword_hit",
  death: "monster_death",
  stole: "pinchbat_steal",
};
/**
 * A Safeback winds up with a sound of its own, as do a Gold Golem and every
 * dungeon's master but the Dragon, who draws breath as a Wyrmling does. A
 * blow on a Safeback's shell rings dull.
 */
const SLAM_SOUND = "windup_slam";
const BREATH_SOUND = "windup_breath";
const SHELL = { sound: "sword_hit", detune: -900 };

/** A chest: shut on its first frame, and its lid comes up over the rest. */
const CHEST = { key: "chest", file: "fx/chest_32.png", ms: 360, open: 3 };
/** The bar over a chest that fills while our hero works on its lock. */
const LOCK = { width: 24, height: 4, above: 8, back: 0x1c1410, fill: 0xe0a83a };
/**
 * The floor a blow is about to land on: the Mintmaster's hammer, a
 * Wyrmling's or the Dragon's fire, a Gold Golem's fists. The sheet has a
 * picture for every way a marked tile can have marked neighbours, so the
 * tiles are drawn with one outline around all of them: a column for each,
 * counted up from the neighbour above, to the right, below and to the left.
 */
const MARK = { key: "mark_red", file: "fx/mark_red_32.png", pulseMs: 250 };
/**
 * A master's blow is marked brighter, each tile in brackets of its own, so
 * that a field of them reads as a zone: two pictures it pulses between.
 */
const EMBER = { key: "mark_ember", file: "fx/mark_ember_32.png", dim: 0.8 };
/** What a key asks the hero to do. */
type Deed = "strike" | "open" | "ability" | "flask" | "draught" | "arm";

/**
 * What flies down a monster's line when it strikes, as far as the first
 * hero in the way: a Thornling's thorn and an Armoured Imp's hook. Each has
 * two frames for every way it can fly, in the rows of a figure's sheet.
 */
type Missile = { key: string; file: string; size: number; reach: number };
const MISSILES: Partial<Record<Kind, Missile>> = {
  [Kind.Thornling]: { key: "thorn", file: "fx/thorn_12.png", size: 12, reach: THORNLING_REACH },
  [Kind.Armoured]: { key: "hook", file: "fx/hook_16.png", size: 16, reach: HOOK_REACH },
};
const MISSILE = { columns: 2, msPerTile: 50 };
/** What is left for a moment on the floor a blow has landed on. */
const SCORCH: Partial<Record<Kind, EffectKey>> = {
  [Kind.Wyrmling]: "fire",
  [Kind.Dragon]: "fire",
  [Kind.Golem]: "fissure",
};

/**
 * A pet at our hero's heels. It never fights and nothing can hurt it. The
 * hound growls and looks to another hero who comes within `HOUND_TILES`;
 * the ferret runs to a shut chest it can reach in `FERRET_TILES` steps and
 * waits by it.
 */
const PETS: Partial<Record<Gear, { key: string; file: string }>> = {
  [Gear.Hound]: { key: "pet_hound", file: "pets/pet_hound_48.png" },
  [Gear.Ferret]: { key: "pet_ferret", file: "pets/pet_ferret_48.png" },
};
/**
 * A pet is drawn small in a hero's cell, with its feet this far down it. It
 * keeps a tile behind its hero and closes a part of the gap in every frame.
 */
const PET = {
  columns: 20,
  clips: { idle: { from: 0, to: 3, rate: 4 }, walk: { from: 4, to: 9, rate: 12 } },
  catchUp: 0.1,
  restPx: 3,
  size: 48,
  feet: 44 / 48,
};
const HOUND_TILES = 10;
const FERRET_TILES = 8;
/** The four tiles beside one, as steps. */
const SIDES = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const;
/** A tile of the floor. */
type Tile = { x: number; y: number };
/** The column of light at the gate: where the hero's feet are in its frame, and when they are gone. */
const STEP_OUT = { feet: [24 / 48, 86 / 96] as const, goneAfterMs: 180 };
/** How many seconds before the gate opens are counted down aloud. */
const GATE_COUNTED = 5;
/** How long a blow near the hero holds the picture, how slow it runs meanwhile, and how near is near. */
const HIT_STOP = { ms: 55, pace: 0.05, tiles: 3 };
/** The figure a blow leaves over a monster: how it is written, how far it rises and for how long. */
const FIGURES = '"JetBrains Mono", monospace';
const DAMAGE = {
  style: {
    fontFamily: "Pixelify Sans",
    fontSize: "10px",
    color: "#e8e0cf",
    stroke: "#0b1418",
    strokeThickness: 3,
  },
  risePx: 14,
  ms: 550,
};
/** What a kill left stands over it a moment longer than a blow's figure, one line to a good. */
const LOOT = { risePx: 18, holdMs: 250, ms: 700, rowPx: 12 };
/**
 * The Old Mint's coin press strikes as the Mintmaster wakes: the landmark
 * it is, how often it comes down, and the coins it spits out, which fall
 * from this far above the floor around it.
 */
const PRESS = {
  marker: "landmark:coin_press",
  strikes: 3,
  coins: 10,
  fromPx: 72,
  spreadPx: 56,
  ms: 700,
};
/** How solid a hero looks to their own player while a shade draught hides them. */
const SHADED = 0.45;

/**
 * What an ability looks like where it lands. Oswin's bomb and Brannoc's
 * crack are drawn in ways of their own, and Mags's purse is drawn where the
 * chain has it.
 */
const ABILITIES: Partial<Record<Hero, EffectKey>> = {
  [Hero.Garrick]: "shield",
  [Hero.Wren]: "dash",
  [Hero.Sylvae]: "vine",
  [Hero.Kestrel]: "shadowstep",
  [Hero.Pell]: "notes",
};
/** The frost bursts over the tiles around where the bomb lands. */
const FROST_SCALE = 2;

const TURN = {
  [Direction.Right]: 0,
  [Direction.Down]: 90,
  [Direction.Left]: 180,
  [Direction.Up]: 270,
};

/** Queues the effects and sounds of a run. The first scene loads them, so no run waits for them. */
export function loadRun(loader: Phaser.Loader.LoaderPlugin): void {
  for (const [key, { file, size, wide }] of Object.entries<Effect>(EFFECTS)) {
    loader.spritesheet(key, `assets/${file}`, { frameWidth: wide ?? size, frameHeight: size });
  }
  for (const { key, file } of [CHEST, MARK, EMBER]) {
    loader.spritesheet(key, `assets/${file}`, { frameWidth: TILE, frameHeight: TILE });
  }
  for (const { key, file } of Object.values(PETS)) {
    loader.spritesheet(key, `assets/${file}`, { frameWidth: PET.size, frameHeight: PET.size });
  }
  for (const { key, file, size } of Object.values(MISSILES)) {
    loader.spritesheet(key, `assets/${file}`, { frameWidth: size, frameHeight: size });
  }
  for (const { good, icon } of GOODS) loader.image(`loot_${good}`, `assets/icons/${icon}.png`);
}

/**
 * The sounds of a run. There are many, and none is heard in town, so the
 * square does not wait for them: they are fetched once it is up.
 */
export function loadRunSounds(loader: Phaser.Loader.LoaderPlugin): void {
  for (const key of SOUNDS) loader.audio(key, soundFiles(key));
}

export function animateRun(anims: Phaser.Animations.AnimationManager): void {
  for (const [key, { ms, turns }] of Object.entries<Effect>(EFFECTS)) {
    const frames = anims.generateFrameNumbers(key);
    if (!turns) {
      anims.create({ key, frames, duration: ms });
      continue;
    }
    const row = frames.length / ROWS.length;
    ROWS.forEach((facing, at) =>
      anims.create({
        key: `${key}.${facing}`,
        frames: frames.slice(at * row, (at + 1) * row),
        duration: ms,
      }),
    );
  }
  // A pet's sheet is laid out like a hero's: a row for each way it can look.
  for (const { key } of Object.values(PETS)) {
    ROWS.forEach((facing, row) => {
      for (const [clip, { from, to, rate }] of Object.entries(PET.clips)) {
        const [start, end] = [row * PET.columns + from, row * PET.columns + to];
        const frames = anims.generateFrameNumbers(key, { start, end });
        anims.create({ key: `${key}.${clip}.${facing}`, frames, frameRate: rate, repeat: -1 });
      }
    });
  }
  anims.create({
    key: CHEST.key,
    frames: anims.generateFrameNumbers(CHEST.key, { start: 1 }),
    duration: CHEST.ms,
  });
}

/** How fast the camera closes in on a hero who has fallen. */
const FALL_PUSH_MS = 900;

/** The run as the player sees and hears it. Everything shown comes from the session. */
export class Play extends Phaser.Scene {
  /** The name of the map that is laid out, or on its way. */
  private map?: Drawn;
  private dungeon?: Dungeon;
  private hero?: HeroActor;
  /** The glow the hero carries, so that they are found in the darkest room. */
  private lantern?: Phaser.GameObjects.Image;
  private ring?: Phaser.GameObjects.Sprite;
  /** How the Usurer's letter was last seen: not there, sealed or open. */
  private letter = "";
  private rivals = new Map<number, RivalActor>();
  private outSince?: number;
  private watched?: RivalActor;
  private monsters: MonsterActor[] = [];
  /** Where each monster aimed when it was last looked at: a thorn flies that way. */
  private aims: (Direction | undefined)[] = [];
  /** What health each monster had when it was last looked at: a blow shows what it took. */
  private healths: number[] = [];
  private moon = false;
  /** The chests of the run, each with whether it has been seen open. */
  private chests: { sprite: Phaser.GameObjects.Sprite; open: boolean }[] = [];
  /** The bar over the chest our hero is opening: its back and what has filled. */
  private lock?: Phaser.GameObjects.Rectangle[];
  /** Our hero's pet, if they wear one, and whether the hound has growled at who is near. */
  private pet?: Phaser.GameObjects.Sprite;
  private growled = false;
  /** Where the ferret last looked for a chest from, and what it found there. */
  private sniffed?: { from: string; found?: { spot: Tile; chest: Tile } };
  /** The Mintmaster asleep at his press, until he wakes. */
  private sleeper?: Phaser.GameObjects.Sprite;
  /** Mags's false purse, for as long as it lies there. */
  private purse?: Phaser.GameObjects.Sprite;
  /** The marked floor each monster is about to strike, for as long as it has its aim. */
  private marks: Phaser.GameObjects.Image[][] = [];
  private usurers: Usurer[] = [];
  private merchants: Bystander[] = [];
  /** Arrows at the edge of the screen: to the open gate, and to the Merchant while there is something to sell. */
  private toGate?: Pointer;
  private toMerchant?: Pointer;
  /** And one in ember, to a Thornling that aims at the hero from out of sight. */
  private toThorn?: Pointer;
  private atStall = false;
  private borrowed = 0n;
  private loot: bigint[] = [];
  private fragments: number[] = [];
  private potions = 0;
  private heartAt = 0n;
  private wake = 0;
  private thrown = 0n;
  private collector?: Collector;
  private hunted = false;
  private fees = 0n;
  private gateOpen = false;
  private petFaces = Direction.Down;
  /** Whether time is up and the hounds are out. */
  private houndsOut = false;
  /** The last second of the gate's countdown that was heard. */
  private counted = 0;
  /** What the hero has found so far: a new find is heard. */
  private found = Gear.None;
  /** The loan owed last frame: when it doubles, the Usurer has called. */
  private loan = 0n;
  private left = false;
  private walking?: Walking;
  private strike: Phaser.Input.Keyboard.Key[] = [];
  private open?: Phaser.Input.Keyboard.Key;
  private ability?: Phaser.Input.Keyboard.Key;
  private shaded = false;
  /** Whether the picture is held for a blow that has just landed. */
  private held = false;
  private flask?: Phaser.Input.Keyboard.Key;
  private draught?: Phaser.Input.Keyboard.Key;
  private arm?: Phaser.Input.Keyboard.Key;
  private music?: Phaser.Sound.BaseSound;
  private health = 0;
  /** Where our last blow landed: what a kill leaves comes out of there. */
  private struck = { x: 0, y: 0 };
  private queued?: { deed: Deed; until: number };
  /** When the newest press of a key in `command` was made. */
  private pressedAt = 0;

  constructor(private readonly session: Session) {
    super("play");
  }

  /** Whether our hero stands in the dungeon on screen. */
  get entered(): boolean {
    return this.hero !== undefined;
  }

  create(): void {
    this.collector = new Collector(this);
    this.walking = new Walking(this);
    this.toGate = new Pointer(this, POINTS.gate);
    this.toMerchant = new Pointer(this, POINTS.merchant);
    this.toThorn = new Pointer(this);
    this.strike = ["SPACE", "J"].map((name) => this.input.keyboard!.addKey(name));
    // E is also the key of the gate and the Merchant, which the page listens for itself.
    this.open = this.input.keyboard!.addKey("E", false);
    this.ability = this.input.keyboard!.addKey("C", false);
    this.flask = this.input.keyboard!.addKey("R", false);
    this.draught = this.input.keyboard!.addKey("V", false);
    this.arm = this.input.keyboard!.addKey("T", false);

    this.cameras.main.setRoundPixels(true);
    this.scale.on(Phaser.Scale.Events.RESIZE, () => fitCamera(this, RUN_HEIGHT));
    fitCamera(this, RUN_HEIGHT);
  }

  update(time: number): void {
    const { session } = this;
    if (!session.inRun()) {
      // The run is over: its figures go, and the player is back in town.
      this.clear();
      this.music?.stop();
      return void this.scene.switch("town");
    }
    if (session.map !== undefined && session.map !== this.map) this.build(session.map);
    if (!this.dungeon) return;
    if (!this.hero) {
      if (session.stage !== "playing") return;
      this.enter();
    }
    this.dungeon.update(time);
    if (session.stage === "playing") this.command(time);
    else this.quiet();

    const stepMs = (Number(session.stepSlots()) * 1000) / Number(SLOTS_PER_SECOND);
    // A monster that got to the tile first shoves the hero back off it.
    const { bumped, leaned } = session;
    session.bumped = session.leaned = undefined;
    // What stands on a tile the hero was kept off shows it was in the way.
    const blocker = (tile?: { x: number; y: number }) => {
      if (!tile) return;
      const index = session.monsters?.list.findIndex(
        (monster) => monster.health > 0 && covers(monster, tile.x, tile.y),
      );
      this.monsters[index ?? -1]?.shrug();
    };
    blocker(bumped ?? leaned);
    if (leaned && !bumped) this.hero?.bump();
    this.hero!.update(session.hero.x, session.hero.y, session.facing, bumped ? SHOVE_MS : stepMs);
    const { x: heroX, y: heroY, visible } = this.hero!.sprite;
    this.lantern?.setPosition(heroX, heroY);
    // Over their shadow and under the hero, its middle a pixel above the feet.
    this.ring
      ?.setPosition(heroX, heroY - 1)
      .setDepth(heroY - 0.5)
      .setVisible(visible);
    const inside = !!session.player && session.isInside(session.player);
    const { floor } = session;
    this.toGate!.point(
      inside && this.gateOpen && floor
        ? { x: (floor.gate.x + 0.5) * TILE, y: (floor.gate.y + 0.5) * TILE }
        : undefined,
    );
    this.toMerchant!.point(
      inside && session.bidForAll() > 0n ? this.merchants[0]?.sprite : undefined,
    );
    // A thorn flies further than the screen shows.
    const thorn = session.monsters?.list.find((monster, index) => {
      const aim = this.aims[index];
      if (monster.kind !== Kind.Thornling || monster.health === 0 || aim === undefined)
        return false;
      const line = floor ? ray(floor, monster, aim, THORNLING_REACH) : [];
      return line.some(({ x, y }) => x === session.hero.x && y === session.hero.y);
    });
    this.toThorn!.point(
      inside && thorn ? { x: (thorn.x + 0.5) * TILE, y: (thorn.y + 0.5) * TILE } : undefined,
    );
    this.merchants.forEach((merchant) => merchant.notice(this.hero!.sprite));
    const health = session.health();
    if (health < this.health) {
      this.cameras.main.shake(120, 0.004);
      this.hero!.hurt();
      this.ring?.stop().setTexture(RING.hurt);
      this.time.delayedCall(RING.hurtMs, () => this.ring?.play(RING.key));
      const { x, y } = session.hero;
      if (session.floor?.burns(x, y)) this.effect("fire", x, y);
      this.sound.play(health > 0 ? "hero_hit" : "death");
      if (health === 0) {
        this.hero!.fall(true);
        // The camera closes in on where they lie, by a whole step so the pixels stay
        // sharp once it is there, and their light is turned up over them.
        const camera = this.cameras.main;
        camera.zoomTo(camera.zoom + 1, FALL_PUSH_MS, "Sine.easeOut");
        this.lantern?.setAlpha(Math.min(1, LANTERN.alpha * 2));
      }
    }
    this.health = health;
    this.hero!.under(session.worksFor(Potion.Haste) > 0, session.worksFor(Potion.Strength) > 0);
    // Said over their head, so that a swing that does not come is no riddle,
    // and a price on it for as long as someone can still collect it.
    this.hero!.label(session.reeling() ? "REELING" : "", ALARM);
    const price = session.player && session.isInside(session.player) ? session.bountyOn() : 0n;
    this.hero!.priceTag(price > 0n ? `${coins(price)} on your head` : "");
    // In the shade the hero is half seen, by the player too.
    const shaded = session.shaded();
    if (shaded !== this.shaded) this.hero!.sprite.setAlpha(shaded ? SHADED : 1);
    this.shaded = shaded;
    this.deal();
    this.gate();
    this.chase();
    for (const rival of session.rivals()) {
      const health = session.healthOf(rival);
      let actor = this.rivals.get(rival.seat);
      if (!actor) this.rivals.set(rival.seat, (actor = new RivalActor(this, rival, health)));
      const event = actor.see(rival, health, STEP_MS);
      const bounty = session.isInside(rival) ? session.bountyOn(rival) : 0n;
      // Their name, with a price on their head over it, and an ember ring while one is aimed at them.
      actor.label(session.nameOf(rival));
      actor.priceTag(bounty > 0n ? `${coins(bounty)} on this head` : "");
      actor.aim(session.aimedAt === rival.seat);
      actor.under(
        session.worksFor(Potion.Haste, rival) > 0,
        session.worksFor(Potion.Strength, rival) > 0,
      );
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

    const seats = session.monsters?.bounties.length ?? 0;
    const sky = { moon: this.moon, waves: session.houndWaves() };
    session.monsters?.list.forEach((monster, index, list) => {
      const wasAimed = this.aims[index];
      this.aims[index] = isSome(monster.aim) ? monster.aim.value : undefined;
      // The last places before the Hoarder's and the hounds' are the seats' own: an imp's, or a bot's.
      const seat = index - (list.length - 1 - MAX_HOUNDS - seats);
      const bot = seat >= 0 && seat < seats ? botOf(seat) : undefined;
      const actor = (this.monsters[index] ??= new MonsterActor(this, monster, sky, bot));
      const event = actor.update(monster, TICK_MS, sky);
      const took = (this.healths[index] ?? monster.health) - monster.health;
      this.healths[index] = monster.health;
      if (took > 0 && (event === "hit" || event === "death"))
        this.count(monster.x, monster.y, took);
      if (this.aims[index] !== wasAimed) this.warn(index, monster);
      if (!event) return;
      const { kind } = monster;
      if (event === "strike" && wasAimed !== undefined) {
        this.fly(monster, wasAimed);
        const scorch = SCORCH[kind];
        if (scorch) {
          for (const tile of danger(session.floor!, monster, wasAimed)) {
            this.effect(scorch, tile.x, tile.y);
          }
        }
      }
      const breathes = kind === Kind.Wyrmling || kind === Kind.Dragon;
      const heavy = kind === Kind.Safeback || kind === Kind.Golem || isMaster(kind);
      const windup = breathes ? BREATH_SOUND : heavy ? SLAM_SOUND : MONSTER_SOUNDS.windup;
      const bites = kind === Kind.Hound && event === "strike";
      const sound = event === "windup" ? windup : bites ? "hellhound_bite" : MONSTER_SOUNDS[event];
      if (sound) this.sound.play(sound);
      if (event === "woke") this.woke(monster);
      if (event === "strike" && kind === Kind.Mintmaster)
        this.effect("shockwave", monster.x, monster.y);
      if (event === "strike" && (kind === Kind.Mintmaster || kind === Kind.Dragon))
        this.cameras.main.shake(140, 0.007);
      if (event === "hit") {
        this.effect("hit", monster.x, monster.y);
        // A blow that lands is felt, a little less than one that is taken.
        this.cameras.main.shake(70, 0.002);
        this.hold(monster);
      }
      if (event === "death") {
        this.hold(monster);
        this.effect("puff", monster.x, monster.y);
        // The Usurer's own pay nothing: no coin leaps out of an imp or a hound.
        if (kind !== Kind.Imp && kind !== Kind.Hound) {
          this.effect("coins", monster.x, monster.y);
          this.sound.play("coin_pickup", { delay: 0.15 });
        }
      }
    });
    this.stock();
    this.pick();
    this.doze();
    this.moonlight();
    this.bait();
    this.heel();
  }

  /**
   * A blow that lands close to the hero holds the picture for a moment, so
   * it has weight. Only what is drawn stands still: the chain plays on.
   */
  private hold(monster: Monster): void {
    const { x, y } = this.session.hero;
    if (this.held || Math.abs(monster.x - x) + Math.abs(monster.y - y) > HIT_STOP.tiles) return;
    this.held = true;
    this.anims.globalTimeScale = this.tweens.timeScale = HIT_STOP.pace;
    window.setTimeout(() => {
      this.anims.globalTimeScale = this.tweens.timeScale = 1;
      this.held = false;
    }, HIT_STOP.ms);
  }

  /** Keeps the hero's pet behind them, or by what it has scented. */
  private heel(): void {
    const { session, hero } = this;
    const worn = session.player?.worn[1] ?? Gear.None;
    const sheet = PETS[worn];
    if (!sheet || !hero || !session.isInside(session.player!)) {
      this.pet?.destroy();
      return void (this.pet = undefined);
    }
    const { x, y } = session.hero;
    const far = (at: Tile) => Math.abs(at.x - x) + Math.abs(at.y - y);
    const nearest = <T extends Tile>(all: T[], within: number) =>
      all
        .filter((at) => far(at) <= within)
        .reduce<T | undefined>((best, at) => (!best || far(at) < far(best) ? at : best), undefined);
    // A step from a tile toward another, along the longer way between them.
    const toward = (from: Tile, to: Tile): Tile => {
      const [dx, dy] = [to.x - from.x, to.y - from.y];
      return Math.abs(dx) >= Math.abs(dy)
        ? { x: from.x + Math.sign(dx), y: from.y }
        : { x: from.x, y: from.y + Math.sign(dy) };
    };

    // A tile behind the hero, unless the pet has scented something.
    let spot: Tile = {
      x: x + (session.facing === Direction.Left ? 1 : session.facing === Direction.Right ? -1 : 0),
      y: y + (session.facing === Direction.Up ? 1 : session.facing === Direction.Down ? -1 : 0),
    };
    let watches: Tile | undefined;
    if (worn === Gear.Hound) {
      // The hound stands on the side of the hero a rival is on.
      const rivals = session.rivals().filter((rival) => session.isInside(rival));
      const rival = nearest(rivals, HOUND_TILES);
      if (rival && !this.growled) this.sound.play("hound_growl");
      this.growled = rival !== undefined;
      const side = rival && toward(session.hero, rival);
      if (side && !session.isSolid(side.x, side.y)) spot = side;
    } else {
      const found = this.sniff();
      if (found) [spot, watches] = [found.spot, found.chest];
    }

    const [sx, sy] = [spot.x - x, spot.y - y];
    const [tx, ty] = [hero.sprite.x + sx * TILE, hero.sprite.y + sy * TILE];
    const pet = (this.pet ??= this.add.sprite(tx, ty, sheet.key).setOrigin(0.5, PET.feet));
    const [gx, gy] = [tx - pet.x, ty - pet.y];
    const moving = Math.abs(gx) + Math.abs(gy) > PET.restPx;
    if (moving) {
      pet.setPosition(pet.x + gx * PET.catchUp, pet.y + gy * PET.catchUp);
      // It looks where it runs, and goes on looking there when it stops. On
      // a slant it keeps the way it had, so that it does not turn at every step.
      const [ax, ay] = [Math.abs(gx), Math.abs(gy)];
      if (ax > ay + PET.restPx) this.petFaces = gx > 0 ? Direction.Right : Direction.Left;
      else if (ay > ax + PET.restPx) this.petFaces = gy > 0 ? Direction.Down : Direction.Up;
    } else if (watches) {
      const [wx, wy] = [watches.x - spot.x, watches.y - spot.y];
      this.petFaces =
        wx > 0 ? Direction.Right : wx < 0 ? Direction.Left : wy > 0 ? Direction.Down : Direction.Up;
    }
    pet.play(`${sheet.key}.${moving ? "walk" : "idle"}.${this.petFaces}`, true);
    pet.setDepth(pet.y);
  }

  /**
   * The shut chest the ferret can get to in the fewest steps, round walls,
   * and the tile on the near side of it where it waits. One the hero stands
   * next to needs no showing. Looked for again only once the hero has moved
   * or a chest has been opened.
   */
  private sniff(): { spot: Tile; chest: Tile } | undefined {
    const { session } = this;
    const key = ({ x, y }: Tile) => `${x},${y}`;
    const shut = new Map(
      (session.monsters?.chests ?? [])
        .filter((chest) => chest.x !== 0 && !chest.open)
        .map((chest) => [key(chest), chest]),
    );
    const from = `${key(session.hero)} ${shut.size}`;
    if (this.sniffed?.from === from) return this.sniffed.found;
    let found: { spot: Tile; chest: Tile } | undefined;
    const seen = new Set([key(session.hero)]);
    let ring: Tile[] = [session.hero];
    search: for (let steps = 0; steps < FERRET_TILES; steps++) {
      const next: Tile[] = [];
      for (const at of ring) {
        for (const [dx, dy] of SIDES) {
          const to = { x: at.x + dx, y: at.y + dy };
          const chest = shut.get(key(to));
          if (chest) {
            if (steps > 0) found = { spot: at, chest };
            break search;
          }
          if (seen.has(key(to)) || session.isSolid(to.x, to.y)) continue;
          seen.add(key(to));
          next.push(to);
        }
      }
      ring = next;
    }
    this.sniffed = { from, found };
    return found;
  }

  /** Lays a false purse where the chain has one, whoever threw it. */
  private bait(): void {
    const lure = this.session.lure();
    if (!lure === !this.purse) return;
    this.purse?.destroy();
    this.purse = undefined;
    if (!lure) return;
    const at = { x: lure.x * TILE + TILE / 2, y: lure.y * TILE + TILE / 2 };
    this.purse = this.add.sprite(at.x, at.y, "purse").setDepth((lure.y + 1) * TILE);
    this.purse.play({ key: `purse.${Direction.Down}`, repeat: -1 });
  }

  /** Lays the dungeon's master down where the map has him for as long as he sleeps. */
  private doze(): void {
    const { session } = this;
    const asleep = session.masterSleeps() && !!session.floor;
    if (asleep === !!this.sleeper) return;
    this.sleeper?.destroy();
    const press = session.floor?.press;
    const master = DUNGEONS[session.run?.dungeon ?? Place.OldMint].kind;
    this.sleeper = asleep && press ? sleepingMaster(this, master, press.x, press.y) : undefined;
  }

  /**
   * The moon rises over Blackwood and sets again: heard, and seen as a pale
   * light at the edges of the screen that leaves the fight in the middle be.
   */
  private moonlight(): void {
    const moon = this.session.moonIsUp();
    if (moon === this.moon) return;
    this.moon = moon;
    if (!moon) return;
    this.sound.play("alpha_howl");
    const frame = document.getElementById("game");
    frame?.classList.remove("moonrise");
    void frame?.offsetWidth;
    frame?.classList.add("moonrise");
    setTimeout(() => frame?.classList.remove("moonrise"), MOONRISE_MS);
  }

  /** A thorn or a hook flies down its monster's line: as far as it reaches, to the first wall or into a hero. */
  private fly(monster: Monster, way: Direction): void {
    const missile = MISSILES[monster.kind];
    if (!missile) return;
    const { x, y } = monster;
    const line = ray(this.session.floor!, monster, way, missile.reach);
    const struck = line.findIndex((tile) =>
      this.session.party.some((hero) => hero.x === tile.x && hero.y === tile.y),
    );
    const tiles = struck < 0 ? line.length : struck + 1;
    if (tiles === 0) return;
    const to = line[tiles - 1];
    const centre = (tile: number) => tile * TILE + TILE / 2;
    const frame = ROWS.indexOf(way) * MISSILE.columns;
    const flying = this.add.sprite(centre(x), centre(y), missile.key, frame);
    flying.setDepth((Math.max(y, to.y) + 1) * TILE);
    this.tweens.add({
      targets: flying,
      x: centre(to.x),
      y: centre(to.y),
      duration: tiles * MISSILE.msPerTile,
      onComplete: () => flying.destroy(),
    });
  }

  /**
   * Marks the floor a monster's blow will land on for as long as it has its
   * aim, when the blow covers more than a tile. Called when its aim changes.
   */
  private warn(index: number, monster: Monster): void {
    this.unmark(index);
    const aim = this.aims[index];
    if (aim === undefined || monster.health === 0) return;
    const tiles = danger(this.session.floor!, monster, aim);
    const marked = (x: number, y: number) => tiles.some((tile) => tile.x === x && tile.y === y);
    const ember = isMaster(monster.kind);
    const marks = tiles.map(({ x, y }) => {
      const sides = [marked(x, y - 1), marked(x + 1, y), marked(x, y + 1), marked(x - 1, y)];
      const column = sides.reduce((sum, side, bit) => sum + (side ? 1 << bit : 0), 0);
      const [key, frame] = ember ? [EMBER.key, 0] : [MARK.key, column];
      return this.add.image(x * TILE + TILE / 2, y * TILE + TILE / 2, key, frame).setDepth(0);
    });
    if (marks.length === 0) return;
    this.marks[index] = marks;
    // The ember mark has a second picture, which it shows while it is dim.
    const show = (frame: number) =>
      ember ? (_: unknown, mark: Phaser.GameObjects.Image) => void mark.setFrame(frame) : undefined;
    this.tweens.add({
      targets: marks,
      alpha: ember ? EMBER.dim : 0.4,
      duration: MARK.pulseMs,
      yoyo: true,
      repeat: -1,
      onYoyo: show(1),
      onRepeat: show(0),
    });
  }

  /** Takes one monster's marks off the floor, or everyone's. */
  private unmark(index?: number): void {
    const gone = index === undefined ? this.marks.flat() : (this.marks[index] ?? []);
    this.tweens.killTweensOf(gone);
    gone.forEach((mark) => mark.destroy());
    if (index === undefined) this.marks = [];
    else delete this.marks[index];
  }

  /**
   * Stands the chests of the run where the chain has them, and lifts the
   * lid of one that was opened.
   */
  private stock(): void {
    this.session.monsters?.chests.forEach((chest, index) => {
      // A place the run does not use is at (0, 0).
      if (chest.x === 0) return;
      let shown = this.chests[index];
      if (!shown) {
        const foot = (chest.y + 1) * TILE;
        const sprite = this.add.sprite(chest.x * TILE + TILE / 2, foot, CHEST.key);
        sprite.setOrigin(0.5, 1).setDepth(foot);
        // One that was open when the page loaded is not opened again.
        if (chest.open) sprite.setFrame(CHEST.open);
        shown = this.chests[index] = { sprite, open: chest.open };
      }
      if (chest.open === shown.open) return;
      shown.open = true;
      shown.sprite.play(CHEST.key);
      this.effect("coins", chest.x, chest.y);
      this.sound.play("chest_open");
    });
  }

  /** Loads and lays out the map of a run; the old one goes. */
  private build(map: Drawn): void {
    this.map = map;
    this.clear();
    this.dungeon?.destroy();
    this.dungeon = undefined;
    this.usurers.forEach((usurer) => usurer.destroy());
    this.usurers = [];
    this.merchants.forEach((merchant) => merchant.destroy());
    this.merchants = [];
    Dungeon.load(this, map).then(
      (dungeon) => {
        // The map may have changed again while this one was loading.
        if (this.map !== map) return dungeon.destroy();
        this.dungeon = dungeon;
        this.usurers = dungeon.stalls.map((stall) => new Usurer(this, stall));
        this.merchants = dungeon.markers
          .filter((marker) => marker.name === MERCHANT_STALL)
          .map((stall) => Bystander.inShop(this, "merchant", stall));
        this.cameras.main.setBounds(0, 0, dungeon.width, dungeon.height);
      },
      (error) => {
        console.error(error);
        // Forgotten after a moment, so that the next frame loads it again.
        this.time.delayedCall(MAP_AGAIN_MS, () => {
          if (this.map === map) this.map = undefined;
        });
      },
    );
  }

  /** Puts the hero on the map as a run begins. The monsters follow with the first look at them. */
  private enter(): void {
    const { hero } = this.session;
    this.hero = new HeroActor(this, this.session.player!.hero, hero.x, hero.y);
    this.health = this.session.health();
    // What happened before the page was reloaded is not played again.
    this.borrowed = this.session.player?.borrowed ?? 0n;
    this.loot = [...(this.session.player?.loot ?? [])];
    this.fragments = [...(this.session.player?.fragments ?? [])];
    this.potions = drunk(this.session);
    this.heartAt = this.session.player?.nextHeartSlot ?? 0n;
    this.thrown = this.session.player?.thrown ?? 0n;
    this.fees = this.session.fees();
    this.loan = this.session.loanOwed();
    // Another run is another map: the ferret looks afresh.
    this.sniffed = undefined;
    this.left = !!this.session.player?.leftAtSlot;
    if (this.left) this.hero.hide();
    else if (this.health === 0) this.hero.fall(true);
    this.outSince = this.watched = undefined;
    this.hunted = false;
    this.gateOpen = this.session.gateOpensIn() === 0;
    this.found = this.session.player?.find ?? Gear.None;
    this.letter = "";
    this.counted = 0;
    this.houndsOut = false;
    this.moon = this.session.moonIsUp();
    this.dungeon!.showGate(this.gateOpen ? GATE_LIT : 0);
    // A run that follows a fall is watched from the usual distance again.
    this.cameras.main.zoomEffect.reset();
    fitCamera(this, RUN_HEIGHT);
    if (!this.anims.exists(RING.key)) {
      const frames = this.anims.generateFrameNumbers(RING.key, {});
      this.anims.create({ key: RING.key, frames, duration: 2 * RING.everyMs, repeat: -1 });
    }
    this.ring = this.add.sprite(this.hero.sprite.x, this.hero.sprite.y, RING.key).play(RING.key);
    drawGlow(this);
    this.lantern = this.add
      .image(this.hero.sprite.x, this.hero.sprite.y, LANTERN.key)
      .setTint(LANTERN.tint)
      .setAlpha(LANTERN.alpha)
      .setBlendMode(Phaser.BlendModes.ADD)
      .setDepth(LIGHT_DEPTH + 1);
    this.cameras.main.startFollow(this.hero.sprite, true, 0.2, 0.2);
    this.cameras.main.centerOn(this.hero.sprite.x, this.hero.sprite.y);

    const loop = `music_${loopOf(this.map!)}_loop`;
    if (this.music?.key !== loop) {
      this.music?.destroy();
      this.music = this.sound.add(loop, { loop: true });
    }
    this.tweens.killTweensOf(this.music);
    // The pace is set back too: the last run may have ended with the gate open.
    this.music.play({ volume: 0, rate: 1 });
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
      // His seal goes into the wax, and then his tune.
      this.sound.play("seal_press");
      this.sound.play("pact_signed", { delay: 0.25 });
      this.effect("coins", session.hero.x, session.hero.y);
    }
    this.borrowed = borrowed;
    // A good gone from the pouch while the hero is still inside was sold to
    // the Merchant. One that grew came out of what the last blow fell on.
    const loot = [...(session.player?.loot ?? [])];
    const sold = loot.some((held, good) => held < (this.loot[good] ?? 0n));
    if (sold && !session.player?.leftAtSlot) {
      this.sound.play("merchant_sale");
      this.effect("coins", session.hero.x, session.hero.y);
    }
    const gains = GOODS.filter(({ good }) => loot[good] > (this.loot[good] ?? 0n));
    gains.forEach(({ good, colour }, row) => {
      const gained = pieces(good, loot[good] - (this.loot[good] ?? 0n));
      this.gain(this.struck.x, this.struck.y, row, good, `+${gained}`, colour);
    });
    this.loot = loot;
    // A fragment bursts in its colour where the blow fell. A potion is
    // drunk the moment it is brewed: the fragments it took say which one.
    const fragments = [...(session.player?.fragments ?? [])];
    const potions = drunk(session);
    const struck = this.struck;
    fragments.forEach((held, colour) => {
      const before = this.fragments[colour] ?? 0;
      if (held > before) {
        this.effect(POTIONS[colour].burst, struck.x, struck.y);
        this.sound.play("essence_pickup");
      } else if (held < before && potions > this.potions) {
        this.effect(POTIONS[colour].drink, session.hero.x, session.hero.y);
        this.sound.play(POTIONS[colour].sound);
      }
    });
    [this.fragments, this.potions] = [fragments, potions];
    // A kill that left a heart sets the time of the next one.
    const heartAt = session.player?.nextHeartSlot ?? 0n;
    if (heartAt > this.heartAt) this.heart(struck.x, struck.y);
    this.heartAt = heartAt;
  }

  /** A heart comes out of the monster that left it and flies to the hero, who is the better for it. */
  private heart(x: number, y: number): void {
    const heart = this.effect("heart", x, y);
    const hero = this.hero!;
    this.time.delayedCall(HEART.fliesAfterMs, () => {
      // The streak behind it is drawn pointing right.
      const to = { x: hero.sprite.x, y: hero.sprite.y - TILE / 2 };
      heart.setRotation(Phaser.Math.Angle.Between(heart.x, heart.y, to.x, to.y));
      this.tweens.add({ targets: heart, ...to, duration: HEART.flightMs });
    });
    heart.once(Phaser.GameObjects.Events.DESTROY, () => {
      if (!hero.sprite.active) return;
      hero.mend();
      this.effect("heal", this.session.hero.x, this.session.hero.y);
      this.sound.play("heart_pickup");
    });
  }

  /**
   * A monster rose out of the floor: the Hoarder and the Mintmaster for all
   * to hear, a slime only from near by.
   */
  private woke({ kind, x, y }: Monster): void {
    if (kind === Kind.Hoarder) return void this.sound.play("hoarder_wakes");
    if (isMaster(kind)) {
      this.cameras.main.shake(400, 0.004);
      if (kind === Kind.Mintmaster) this.strikeCoins();
      return void this.sound.play(kind === Kind.Alpha ? "alpha_howl" : "mintmaster_wakes");
    }
    const { hero } = this.session;
    if (Math.abs(x - hero.x) + Math.abs(y - hero.y) > WAKES.within) return;
    this.wake = (this.wake + Phaser.Math.Between(1, WAKES.takes.length - 1)) % WAKES.takes.length;
    this.sound.play(WAKES.takes[this.wake], {
      detune: Phaser.Math.Between(-WAKES.detune, WAKES.detune),
    });
  }

  /** Every coin press of the map comes down a few times, and coins rain around it. */
  private strikeCoins(): void {
    for (const press of this.dungeon!.markers.filter((marker) => marker.name === PRESS.marker)) {
      const foot = press.y + press.height;
      const striking = this.add.sprite(press.x, foot, "press").setOrigin(0, 1);
      striking.setDepth(foot + 0.5).play({ key: "press", repeat: PRESS.strikes - 1 });
      striking.once(Phaser.Animations.Events.ANIMATION_COMPLETE, () => striking.destroy());
      for (let i = 0; i < PRESS.coins; i++) {
        const x = press.x + press.width / 2 + Phaser.Math.Between(-PRESS.spreadPx, PRESS.spreadPx);
        const y = foot + Phaser.Math.Between(-8, 24);
        const coin = this.add
          .sprite(x, y - PRESS.fromPx, "coin_fall")
          .setDepth(y)
          .setAlpha(0);
        coin.play({ key: "coin_fall", repeat: -1 });
        this.tweens.add({
          targets: coin,
          y,
          delay: i * 120,
          onStart: () => coin.setAlpha(1),
          duration: PRESS.ms,
          ease: "Quad.easeIn",
          onComplete: () => coin.destroy(),
        });
      }
    }
  }

  /** The gate rises when it opens, a called-in debt is heard, and whoever pays walks out. */
  private gate(): void {
    const { session, dungeon } = this;
    // The last five seconds before it opens are counted down, one sound to
    // a second, and so are the last before the hounds come and before it shuts.
    const overtime = session.overtimeLeft();
    const next = session.gateOpensIn() || (overtime ?? session.secondsLeft());
    const left = Math.ceil(next);
    if (left >= 1 && left <= GATE_COUNTED && left !== this.counted) {
      this.counted = left;
      this.sound.play(`gate_countdown_${left}`);
    }
    if (overtime !== undefined && !this.houndsOut) {
      this.houndsOut = true;
      this.sound.play("hellhound_howl");
      this.cameras.main.shake(400, 0.006);
      if (this.music) {
        this.tweens.add({ targets: this.music, ...MUSIC.hunted, duration: MUSIC.fadeMs });
      }
    }
    if (!this.gateOpen && session.gateOpensIn() === 0) {
      this.gateOpen = true;
      this.sound.play("gate_open");
      if (this.music) {
        this.tweens.add({ targets: this.music, ...MUSIC.urged, duration: MUSIC.fadeMs });
      }
      this.tweens.addCounter({
        from: 0,
        to: GATE_LIT,
        duration: 600,
        onUpdate: (tween) => dungeon!.showGate(Math.floor(tween.getValue() ?? 0)),
      });
    }
    const find = session.player?.find ?? Gear.None;
    // The Usurer's letter is in the bar from the start, and opens when its errand has been read.
    const letter = session.errand ? (session.errand.job === undefined ? "sealed" : "open") : "";
    if (letter !== this.letter) {
      this.letter = letter;
      if (letter) this.sound.play(letter === "open" ? "errand_open" : "errand_handed");
    }
    if (find !== this.found) {
      this.found = find;
      // A beat after the chest's own sound, and only for what is better than common.
      const rarity = find === Gear.None ? "common" : GEAR[find].rarity;
      if (rarity !== "common") this.sound.play(`rare_find_${rarity}`, { delay: 0.3 });
    }
    const loan = session.loanOwed();
    if (this.loan > 0n && loan >= 2n * this.loan) {
      this.sound.play("call_in_alarm");
      this.cameras.main.flash(250, 154, 107, 255);
    }
    this.loan = loan;
    if (!this.left && session.player?.leftAtSlot) {
      this.left = true;
      // A column of light takes the hero where they stand, and they are gone inside it.
      const hero = this.hero!;
      const { x, y } = hero.sprite;
      const column = this.effect("step_out", 0, 0)
        .setPosition(x, y)
        .setOrigin(...STEP_OUT.feet);
      column.setDepth(hero.sprite.depth + 1);
      this.time.delayedCall(STEP_OUT.goneAfterMs, () => hero.hide());
      this.dungeon!.flare("burst");
      this.sound.play("extraction");
    }
  }

  /** The Usurer comes out for whoever he has collected from, and goes when he has them or lost them. */
  private chase(): void {
    const { session } = this;
    const usurer = session.monsters?.usurer;
    if (usurer && isSome(usurer.prey)) this.collector!.follow(usurer, USURER_STEP_TICKS * TICK_MS);
    else this.collector!.leave(session.health() === 0);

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

    // An imp's fee leaves the purse where the hero stands.
    const fees = session.fees();
    if (fees > this.fees) {
      this.effect("coins", session.hero.x, session.hero.y);
      this.sound.play("coin_pickup");
    }
    this.fees = fees;

    const hunted = session.hunted();
    if (hunted === this.hunted) return;
    this.hunted = hunted;
    if (hunted) this.sound.play("usurer_laugh");
    else if (session.health() === 0) this.sound.play("chase_caught");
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
    this.queued = undefined;
    this.hero?.destroy();
    this.hero = undefined;
    this.lantern?.destroy();
    this.lantern = undefined;
    this.ring?.destroy();
    this.ring = undefined;
    this.rivals.forEach((rival) => rival.destroy());
    this.rivals.clear();
    this.monsters.forEach((monster) => monster.destroy());
    this.monsters = [];
    this.aims = [];
    this.healths = [];
    this.chests.forEach((chest) => chest.sprite.destroy());
    this.chests = [];
    this.lock?.forEach((bar) => bar.destroy());
    this.lock = undefined;
    this.sleeper?.destroy();
    this.sleeper = undefined;
    this.pet?.destroy();
    this.pet = undefined;
    this.growled = this.shaded = false;
    this.purse?.destroy();
    this.purse = undefined;
    this.toGate?.point();
    this.toMerchant?.point();
    this.toThorn?.point();
    this.unmark();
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

  /**
   * Turns the keys held into steps and swings, and E into opening the chest
   * next to the hero. A key pressed in the middle of a step is kept for a
   * moment, so that it takes the hero's next free one.
   */
  private command(time: number): void {
    const { session, pressedAt } = this;
    // A press counts once, even one let go of before this frame, and only while it is fresh.
    const now = performance.now();
    const down = (key?: Phaser.Input.Keyboard.Key) =>
      !!key && key.timeDown > pressedAt && now - key.timeDown < KEPT_MS;
    const keys: [Deed, (Phaser.Input.Keyboard.Key | undefined)[]][] = [
      ["strike", this.strike],
      ["open", [this.open]],
      ["ability", [this.ability]],
      ["flask", [this.flask]],
      ["draught", [this.draught]],
      ["arm", [this.arm]],
    ];
    const [pressed] = keys.filter(([, held]) => held.some(down)).map(([deed]) => deed);
    for (const [, held] of keys) {
      for (const key of held) this.pressedAt = Math.max(this.pressedAt, key?.timeDown ?? 0);
    }
    if (pressed) this.queued = { deed: pressed, until: time + KEPT_MS };
    if (this.queued && time > this.queued.until) this.queued = undefined;
    if (this.queued && session.canAct()) {
      this.perform(this.queued.deed);
      this.queued = undefined;
    }
    const direction = this.walking!.held();
    if (direction !== undefined && session.step(direction)) this.walking!.stepped();
  }

  /** Does what a key asked for. */
  private perform(deed: Deed): void {
    const { session } = this;
    if (deed === "strike") {
      const struck = session.swing();
      if (struck) this.swing(struck);
    } else if (deed === "open") {
      const chest = session.openChest();
      // Its fragments burst out of the chest, as those of a kill do out of the monster.
      if (chest) this.struck = { x: chest.x, y: chest.y };
    } else if (deed === "ability") {
      const cast = session.useAbility();
      if (cast) this.cast(cast);
    } else if (deed === "flask") {
      // A flask is thrown the way the hero faces, and burns where it bursts.
      const burns = session.useWare(Ware.Flask);
      if (!burns) return;
      this.hero!.swing();
      for (const { x, y } of burns) this.effect("fire", x, y);
      this.sound.play("ability_oswin");
    } else if (deed === "arm") {
      const { x, y } = session.hero;
      const to = session.useArm();
      if (!to) return;
      this.hero!.swing();
      const { gear } = session.arm()!;
      if (gear === Gear.Hammer) {
        // The hammer comes down where the hero stands, and the floor rings with it.
        this.effect("shockwave", x, y);
        this.cameras.main.shake(180, 0.006);
        this.sound.play("hammer_slam");
      } else if (gear === Gear.Pike || gear === Gear.Lash) {
        const reach = this.effect(gear === Gear.Pike ? "glaive" : "lash", x, y);
        reach.setOrigin(TILE / 2 / reach.width, 0.5).setAngle(TURN[session.facing]);
        this.sound.play(gear === Gear.Pike ? "swing_spear" : "lash_crack");
      } else {
        // The bolt flies from the hero to where it stops.
        const bolt = this.effect("bolt", x, y).setAngle(TURN[session.facing]);
        this.tweens.add({
          targets: bolt,
          x: to.x * TILE + TILE / 2,
          y: to.y * TILE + TILE / 2,
          duration: EFFECTS.bolt.ms,
          onComplete: () => this.effect("hit", to.x, to.y),
        });
        this.sound.play("crossbow_fire");
      }
      this.struck = to;
    } else if (session.useWare(Ware.Shade)) {
      this.sound.play("potion_brew");
    }
  }

  /** Shows and sounds a swing of our hero's weapon and where it landed. */
  private swing(struck: { x: number; y: number }[]): void {
    const { session } = this;
    const { hero } = session.player!;
    const { sound, effect, sweeps } = WEAPONS[hero];
    const turn = TURN[session.facing];
    this.hero!.swing();
    this.sound.play(sound);
    if (struck.length === 0) return;
    this.struck = struck[0];
    const { x, y } = session.hero;
    if (sweeps) {
      const sweep = this.effect(effect, x, y);
      sweep.setOrigin(TILE / 2 / sweep.width, 0.5).setAngle(turn);
    } else if (hero === Hero.Oswin) {
      const [to] = struck;
      this.tweens.add({
        targets: this.effect("vial", x, y),
        x: to.x * TILE + TILE / 2,
        y: to.y * TILE + TILE / 2,
        duration: EFFECTS.vial.ms,
        onComplete: () => this.effect(effect, to.x, to.y),
      });
    } else {
      // The Brimstone Blade burns where a plain blade cuts.
      const burns = effect === "slash" && session.hasBlade();
      for (const tile of struck)
        this.effect(burns ? "ember" : effect, tile.x, tile.y).setAngle(turn);
      if (burns && struck.length > 0) this.sound.play("blade_cut");
    }
    // A Safeback that has its shell turned to the hero takes nothing from the blow.
    const opposite = (session.facing + 2) % 4;
    session.monsters?.list.forEach((monster, index) => {
      const hit = monster.health > 0 && struck.some((t) => t.x === monster.x && t.y === monster.y);
      if (hit && monster.kind === Kind.Safeback && monster.facing === opposite) {
        this.monsters[index]?.shrug();
        this.sound.play(SHELL.sound, { detune: SHELL.detune });
        session.shrugged = true;
      }
    });
    // Kestrel's blades go deep into a monster that is winding up at something else.
    const aim = session.monsterAt(struck[0].x, struck[0].y)?.aim;
    // The directions go round like a clock, so two on is the one opposite.
    const away = aim && isSome(aim) && aim.value !== opposite;
    if (hero === Hero.Kestrel && away) this.effect("backstab", struck[0].x, struck[0].y);
  }

  /**
   * Fills a bar over the chest our hero is working on, so that standing
   * still reads as work and not as a hitch. It is gone the moment the lock
   * gives or a blow breaks their hold.
   */
  private pick(): void {
    const picks = this.session.picks();
    if (!picks) {
      this.lock?.forEach((bar) => bar.destroy());
      this.lock = undefined;
      return;
    }
    const at = { x: picks.x * TILE + TILE / 2 - LOCK.width / 2, y: picks.y * TILE - LOCK.above };
    this.lock ??= [LOCK.back, LOCK.fill].map((colour) =>
      this.add
        .rectangle(at.x, at.y, LOCK.width, LOCK.height, colour)
        .setOrigin(0, 0.5)
        .setDepth((picks.y + 2) * TILE),
    );
    this.lock[1].setScale(picks.done, 1);
  }

  /** Shows and sounds our hero's ability where it lands. */
  private cast({ hero, direction, from, tiles }: Cast): void {
    const [to] = tiles;
    // The knight's sword stays where it is: he goes in shield first.
    if (hero === Hero.Garrick) this.hero!.bash();
    else this.hero!.swing();
    // The sounds go by the heroes' plain names, whatever they are called on their contracts.
    this.sound.play(`ability_${Hero[hero].toLowerCase()}`);
    // What it kills leaves its fragments there.
    this.struck = to;
    switch (hero) {
      case Hero.Brannoc: {
        const crack = this.effect("crack", from.x, from.y);
        crack.setOrigin(TILE / 2 / crack.width, 0.5).setAngle(TURN[direction]);
        break;
      }
      case Hero.Oswin:
        this.tweens.add({
          targets: this.effect("vial", from.x, from.y),
          x: to.x * TILE + TILE / 2,
          y: to.y * TILE + TILE / 2,
          duration: EFFECTS.vial.ms,
          onComplete: () => this.effect("frost", to.x, to.y, direction).setScale(FROST_SCALE),
        });
        break;
      default: {
        const effect = ABILITIES[hero];
        if (effect) this.effect(effect, to.x, to.y, direction);
      }
    }
  }

  /** What a kill left, as its picture and a figure in its colour that rise off the tile and fade. */
  private gain(x: number, y: number, row: number, good: Good, text: string, color: string): void {
    const at = { x: x * TILE + TILE / 2, y: y * TILE - LOOT.rowPx * row };
    const picture = this.add
      .image(at.x - 2, at.y, `loot_${good}`)
      .setOrigin(1, 1)
      .setScale(0.5);
    const figure = this.add
      // Fractions are told in the font of the figures: its 5 is not taken for an S.
      .text(at.x, at.y, text, { ...DAMAGE.style, fontFamily: FIGURES, color })
      .setOrigin(0, 1)
      .setResolution(this.cameras.main.zoom);
    for (const shown of [picture, figure]) {
      shown.setDepth(Number.MAX_SAFE_INTEGER);
      this.tweens.add({
        targets: shown,
        y: shown.y - LOOT.risePx,
        alpha: 0,
        delay: LOOT.holdMs,
        duration: LOOT.ms,
        ease: "Quad.easeIn",
        onComplete: () => shown.destroy(),
      });
    }
  }

  /** What a blow took, as a figure that rises off the tile and fades. */
  private count(x: number, y: number, took: number): void {
    const figure = this.add
      .text(x * TILE + TILE / 2, y * TILE, String(took), DAMAGE.style)
      .setOrigin(0.5, 1)
      .setResolution(this.cameras.main.zoom)
      .setDepth(Number.MAX_SAFE_INTEGER);
    this.tweens.add({
      targets: figure,
      y: figure.y - DAMAGE.risePx,
      alpha: 0,
      duration: DAMAGE.ms,
      ease: "Quad.easeIn",
      onComplete: () => figure.destroy(),
    });
  }

  /** Plays a one-shot effect over a tile, turned the way a hero faces if it has a row for that. */
  private effect(
    key: EffectKey,
    x: number,
    y: number,
    facing?: Direction,
  ): Phaser.GameObjects.Sprite {
    const sprite = this.add.sprite(x * TILE + TILE / 2, y * TILE + TILE / 2, key);
    sprite.setDepth((y + 2) * TILE).play(facing === undefined ? key : `${key}.${facing}`);
    return sprite.once(Phaser.Animations.Events.ANIMATION_COMPLETE, () => sprite.destroy());
  }
}
