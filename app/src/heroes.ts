import { ahead } from "./game/floor";
import {
  ABILITY_SECONDS,
  ATTACK_SLOTS,
  Direction,
  ESCAPE_SECONDS,
  H_E_A_R_T as HEART,
  Hero,
  LINE_REACH,
  PLAYER_HEALTH,
  SNARE_SECONDS,
  THROW_FAR,
  THROW_NEAR,
} from "./generated";

type Tile = { x: number; y: number };

/** What a weapon reaches, as the program's `Reach` has it. */
type Reach = "front" | "line" | "sweep" | "thrown";

/**
 * One of the eight debtors. `reach`, `swingPercent` and `health` are the
 * program's rules for them, kept here so that the page can show a swing
 * before the chain has answered.
 */
export type Debtor = {
  name: string;
  calling: string;
  /** The sheet they are drawn from. */
  sheet: string;
  /** What kind of debt they are in, and how they came by it. */
  debt: string;
  weapon: string;
  /** What C does, and the seconds it rests after. */
  ability: { name: string; does: string; seconds: bigint };
  /**
   * What they left with the Usurer, its picture among the heirlooms, and
   * the line their story ends on once they are redeemed and have it back.
   */
  heirloom: { name: string; file: string; back: string };
  says: string;
  reach: Reach;
  /** How long a swing takes, in percent of a sword's. */
  swingPercent: bigint;
  /** In tenths of a heart. */
  health: number;
};

export const DEBTORS: Record<Hero, Debtor> = {
  [Hero.Garrick]: {
    name: "Sir Garrick",
    calling: "Knight",
    sheet: "knight",
    debt: "Secured loan. He pawned his sword to pay his men.",
    weapon: "Sword: the tile in front. His armour is worth a heart.",
    says: "Put it on my account.",
    reach: "front",
    swingPercent: 100n,
    health: PLAYER_HEALTH + HEART,
    heirloom: {
      name: "His sword",
      file: "pawned_sword",
      back: "The sword hangs at his side again.",
    },
    ability: {
      name: "Shield bash",
      does: "throws back the monster in front and stops every blow for half a second.",
      seconds: ABILITY_SECONDS,
    },
  },
  [Hero.Wren]: {
    name: "Wren",
    calling: "Thief",
    sheet: "thief",
    debt: "Gang debt. Her guild sold what she owed to the Usurer.",
    weapon: "Dagger: the tile in front, and quick. A heart short.",
    says: "Finders keepers.",
    reach: "front",
    swingPercent: 80n,
    health: PLAYER_HEALTH - HEART,
    heirloom: {
      name: "Her guild token",
      file: "guild_token",
      back: "The guild has no claim on her now.",
    },
    ability: {
      name: "Dash",
      does: "two tiles at once, and no monster catches her on the way.",
      seconds: ESCAPE_SECONDS,
    },
  },
  [Hero.Oswin]: {
    name: "Oswin",
    calling: "Alchemist",
    sheet: "alchemist",
    debt: "Venture loan. He borrowed a fortune to make gold.",
    weapon: `Vials: the first thing ${THROW_NEAR} to ${THROW_FAR} tiles away, slow, no use up close. Brews with fewer fragments, and one potion more.`,
    says: "This time it'll work.",
    reach: "thrown",
    swingPercent: 180n,
    health: PLAYER_HEALTH,
    heirloom: {
      name: "His first flask",
      file: "first_flask",
      back: "The flask is his again. It still holds no gold.",
    },
    ability: {
      name: "Frost bomb",
      does: "bursts around the first monster in its way and slows what lives through it.",
      seconds: ABILITY_SECONDS,
    },
  },
  [Hero.Brannoc]: {
    name: "Brannoc",
    calling: "Dwarf",
    sheet: "dwarf",
    debt: "Foreclosure. He built the vaults, and lost the family mine.",
    weapon: "Axe: the tile in front and the one on either side of it, slow.",
    says: "I dug this. It's mine.",
    reach: "sweep",
    swingPercent: 160n,
    health: PLAYER_HEALTH,
    heirloom: {
      name: "The deed to the vaults",
      file: "vault_deed",
      back: "The vaults he dug are his by deed.",
    },
    ability: {
      name: "Ground crack",
      does: "splits the floor under everything in the three tiles ahead.",
      seconds: ABILITY_SECONDS,
    },
  },
  [Hero.Sylvae]: {
    name: "Sylvae",
    calling: "Elf",
    sheet: "elf",
    debt: "Passage bond. The Blackwood stands surety for her.",
    weapon: `Glaive: ${LINE_REACH} tiles in a line, through whatever stands there.`,
    says: "He'll give it back.",
    reach: "line",
    swingPercent: 130n,
    health: PLAYER_HEALTH,
    heirloom: {
      name: "A seed from the last tree",
      file: "seed_of_the_last_tree",
      back: "The seed is hers to plant.",
    },
    ability: {
      name: "Vine snare",
      does: "holds the first monster in her line still for a moment.",
      seconds: SNARE_SECONDS,
    },
  },
  [Hero.Kestrel]: {
    name: "Kestrel",
    calling: "Assassin",
    sheet: "assassin",
    debt: "Indenture. The Usurer's collector, working off her own advance.",
    weapon:
      "Twin blades: the tile in front. Twice as deep into a monster that winds up at something else.",
    says: "Nothing personal. It's business.",
    reach: "front",
    swingPercent: 100n,
    health: PLAYER_HEALTH,
    heirloom: {
      name: "The unsigned contract",
      file: "unsigned_contract",
      back: "The contract stays unsigned. She works for herself.",
    },
    ability: {
      name: "Shadow step",
      does: "puts her behind the nearest monster with a blade in its back.",
      seconds: ESCAPE_SECONDS,
    },
  },
  [Hero.Pell]: {
    name: "Pell",
    calling: "Satyr",
    sheet: "satyr",
    debt: "Sold royalties. Every tune he plays pays the Usurer.",
    weapon: `Crook: ${LINE_REACH} tiles in a line, and quick. Half as hard on another hero.`,
    says: "Every song I play, he gets paid.",
    reach: "line",
    swingPercent: 100n,
    health: PLAYER_HEALTH,
    heirloom: {
      name: "His pipes",
      file: "his_pipes",
      back: "Every tune he plays is his own again.",
    },
    ability: {
      name: "Panic pipes",
      does: "send every monster near him running.",
      seconds: ESCAPE_SECONDS,
    },
  },
  [Hero.Mags]: {
    name: "Mags",
    calling: "Coiner",
    sheet: "coiner",
    debt: "A fine. Caught striking false HELLER in the Old Mint.",
    weapon: "Mallet: the tile in front, a little slow. It throws a monster two tiles back.",
    says: "Spot the difference.",
    reach: "front",
    swingPercent: 130n,
    health: PLAYER_HEALTH,
    heirloom: {
      name: "Her coin die",
      file: "coin_die",
      back: "The die is hers. She swears she will strike true ones.",
    },
    ability: {
      name: "False purse",
      does: "thrown ahead, it draws the monsters near it away from her.",
      seconds: ESCAPE_SECONDS,
    },
  },
};

/** The slots a swing takes a hero. */
export function swingSlots(hero: Hero): bigint {
  return (ATTACK_SLOTS * DEBTORS[hero].swingPercent) / 100n;
}

/** The two directions across one. */
function sides(direction: Direction): [Direction, Direction] {
  return direction === Direction.Up || direction === Direction.Down
    ? [Direction.Left, Direction.Right]
    : [Direction.Up, Direction.Down];
}

/**
 * The tiles a hero's swing reaches, nearest first, as the program works
 * them out. `taken` says whether a monster or a hero stands on a tile.
 */
export function reached(
  hero: Hero,
  from: Tile,
  direction: Direction,
  isWall: (tile: Tile) => boolean,
  taken: (tile: Tile) => boolean,
): Tile[] {
  const front = ahead(from.x, from.y, direction);
  // Nothing reaches through a wall.
  if (isWall(front)) return [];
  switch (DEBTORS[hero].reach) {
    case "front":
      return [front];
    case "sweep":
      return [front, ...sides(direction).map((side) => ahead(front.x, front.y, side))];
    case "line": {
      const tiles = [front];
      while (tiles.length < LINE_REACH) {
        const last = tiles[tiles.length - 1];
        const next = ahead(last.x, last.y, direction);
        if (isWall(next)) break;
        tiles.push(next);
      }
      return tiles;
    }
    case "thrown": {
      let at = front;
      for (let far = 1; far <= THROW_FAR; far++) {
        // What stands too close is in the way of the throw.
        if (taken(at)) return far >= THROW_NEAR ? [at] : [];
        const next = ahead(at.x, at.y, direction);
        if (isWall(next)) break;
        at = next;
      }
      return [];
    }
  }
}
