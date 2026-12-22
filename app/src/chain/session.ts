import {
  AccountRole,
  createNoopSigner,
  createSolanaRpc,
  fetchEncodedAccount,
  fetchEncodedAccounts,
  isSome,
  type AccountMeta,
  type Address,
  type Instruction,
  type KeyPairSigner,
  type MaybeEncodedAccount,
  type TransactionModifyingSigner,
  type TransactionSigner,
  isSolanaError,
  SOLANA_ERROR__ACCOUNTS__FAILED_TO_DECODE_ACCOUNT,
} from "@solana/kit";
import {
  BAG_MOST,
  CALL_IN_PERCENT,
  ERRAND_PROFIT_PERCENT,
  Job,
  GATE_PERCENT,
  LONG_GATE_PERCENT,
  decodeMonsters,
  decodePlayerState,
  decodeRun,
  Direction,
  Dungeon,
  fetchMaybeBag,
  fetchPlayerState,
  findBagPda,
  findMonstersPda,
  findRecordPda,
  findPlayerPda,
  findRunPda,
  getAttackInstruction,
  getCarryBagInstructionAsync,
  getCarryDebtorInstruction,
  getCarryHellerInstructionAsync,
  getCarryTicketInstructionAsync,
  getAskTideInstruction,
  getBorrowInstruction,
  getBrewPotionInstruction,
  getLootChestInstruction,
  getOpenChestInstruction,
  getUseAbilityInstruction,
  CHEST_SLOTS,
  CRACK_REACH,
  DASH_TILES,
  FROST_FAR,
  PURSE_FAR,
  SNARE_REACH,
  ALCHEMIST_BREW_FRAGMENTS,
  ALCHEMIST_MORE_POTIONS,
  LONG_RUN_HEALS,
  getUseArmInstruction,
  BREW_FRAGMENTS,
  HAMMER_SLOW_PERCENT,
  HASTE_STEP_SLOTS,
  Potion,
  Kind,
  MAX_POTIONS,
  getSellLootInstruction,
  getThrowCoinsInstruction,
  getPlaceBountyInstruction,
  BOUNTY_PERCENT,
  BOUNTY_CAP_PERCENT,
  KEPT_ON_DEATH_PERCENT,
  MAX_HOUNDS,
  MAX_THROWS,
  GATE_SALE_PERCENT,
  MERCHANT_FEE_PERCENT,
  PRICE_CEILING_BPS,
  PRICE_FLOOR_BPS,
  MAX_TICKS_PER_CALL,
  TIDE_TICKS,
  getClosePlayerInstructionAsync,
  getCreateRunInstructionAsync,
  getDelegatePlayerInstructionAsync,
  getReadyRunInstruction,
  getRepayInstructionAsync,
  getStockUpInstructionAsync,
  getJoinRunInstructionAsync,
  getLeaveLobbyInstructionAsync,
  getLeaveRunInstruction,
  getMovePlayerInstruction,
  getSettlePlayerInstruction,
  getSettleRunInstruction,
  getStartRunInstructionAsync,
  getTickRunInstruction,
  H_E_L_L_E_R as HELLER,
  Gear,
  Good,
  Hero,
  INTEREST_BPS_PER_SECOND,
  LOAN_FEE_PERCENT,
  LOAN_PURSES,
  MOON_TICKS,
  LOBBY_SECONDS,
  PAWNISHED_ERROR__ALREADY_STARTED,
  PAWNISHED_ERROR__BLOCKED,
  PAWNISHED_ERROR__ERRAND_OUT,
  PAWNISHED_ERROR__NOT_OVER,
  PAWNISHED_ERROR__OLD_ACTION,
  PAWNISHED_ERROR__TICKS_BEHIND,
  PAWNISHED_ERROR__TOO_SOON,
  PAWNISHED_PROGRAM_ADDRESS,
  Phase,
  RoomSize,
  SLIME_DROP_PERCENT,
  SLOTS_PER_SECOND,
  SOLO_TOLL_PERCENT,
  START_SECONDS,
  STEP_SLOTS,
  TICK_SLOTS,
  TOLL_BURN_PERCENT,
  LATE_TOLL_PERCENT,
  TOLL_CAP_PERCENT,
  TOLL_END_PERCENT,
  TOLL_START_PERCENT,
  type Chest,
  type Monster,
  type Monsters,
  type PlayerState,
  type Run,
  FLASK_FAR,
  getBuyWareInstruction,
  getUseWareInstruction,
  TOKEN_PERCENT,
  TOWN_POTION_PRICE,
  BLADE_PRICE,
  LASH_PRICE,
  Ware,
} from "../generated";
import { ahead, type Floor } from "../game/floor";
import { DEBTORS, reached, swingSlots } from "../heroes";
import { contractOf, cutOf, owing, standings, writeTicket, type Standing } from "./contracts";
import { records, type WalletRecord } from "./records";
import { buy, cancel, list, lots, scrap, trade, type Lot, type Trade } from "./exchange";
import {
  ARM_FAR,
  armWornBy,
  GEAR,
  showing,
  ticketsOf,
  TOKEN_2022,
  type Slot,
  type Ticket,
} from "./gear";
import { TOWN_WARE_PRICES, WARE_LIMITS, WARE_PRICES, type Stock } from "../wares";
import { nearestRegion, ROLLUPS, SOLANA } from "./endpoints";
import { inWords, Refused } from "./errors";
import { GOODS, priceAt, salePrice, tide } from "./market";
import { nameless, Names, Taken } from "./names";
import type { Heller } from "./heller";
import {
  asLobby,
  DUNGEONS,
  type Drawn,
  mapOf,
  masterHealth,
  openLobby,
  paidKills,
  beganAtSlot,
  isLong,
  overtimeSlots,
  runSlots,
  seated,
  seatsOf,
} from "./lobbies";
import { deedsFor, errandOf, paidBack, paidWith, refundCap, Sealed, takeErrand } from "./errand";
import { Rollup } from "./rollup";
import { sendPaidBy } from "./solana";
import { NotPaying, type Sponsor } from "./sponsor";

/** How often the page looks at the wallet and the last run when it opens, and how long between. */
const [LOOKS, LOOK_AGAIN_MS] = [3, 800];

/** Said while the hero goes down to a run. */
const WALKING_DOWN = "Walking down…";
/** How long a line that needs no answer stays up. */
const SAID_MS = 5_000;

export type Stage = "idle" | "entering" | "waiting" | "playing" | "leaving" | "over";

/** How many potions and wares of each kind, in the order of `Potion` and of `Ware`. */
type Bag = { potions: number[]; wares: number[] };
const EMPTY_BAG: Bag = { potions: [0, 0, 0], wares: [0, 0, 0, 0] };

/** Who signs a transaction for Solana: the one who pays, and the hero's wallet. */
type Signers = { payer: TransactionSigner; wallet: TransactionSigner };

/** A run and the wallet whose hero the page plays in it. */
export type Kept = { run: Address; owner: Address };
/** Remembers the run across a reload of the page. */
export type Memory = { get(): Kept | null; set(kept: Kept | null): void };

/** What a run stakes. */
export const PURSE = 25n * HELLER;
const MS_PER_SLOT = 1000 / Number(SLOTS_PER_SECOND);
/** How long we give the rollup and Solana to show an account. */
const PATIENCE_MS = 60_000;
/** How long one question to a chain may go unanswered before it is asked again. */
const ASK_MS = 15_000;
/** A rollup takes its time to hand a run back to Solana on a busy day. */
const HOMECOMING_MS = 180_000;
/**
 * The crank keeps the monsters moving and asks the oracle for the tide. A
 * page steps in only for a tick that is still missing this long after it
 * fell due, and for a mark nobody has asked for this many ticks into a wave.
 */
const LATE_TICK_SLOTS = 30;
/** How many tick transactions go out at once when a run has fallen behind. */
const CATCH_UP_CALLS = 8;
const LATE_ASK_TICKS = 4;
/** A room that nobody else came to in this long is given up, and nobody is sent to one that old. */
const LOBBY_PATIENCE_SECONDS = 300;
/** How long a player has to follow their room to the rollup before someone else sends them. */
const STRAGGLER_MS = 5_000;
/** How many ticks before a tide turns the page may say where it turns to. */
const TURN_NEWS_TICKS = 16;

/** The good a run with this number is after, as the program has it. */
export const wantedIn = (runId: bigint): Good => GOODS[Number(runId % BigInt(GOODS.length))].good;

/**
 * A run is after the good its number names, and the page numbers the runs
 * it starts by the clock: what is wanted changes every quarter of an hour,
 * for everyone alike, so the square can say it before anyone goes down.
 */
export const WANTED_MS = 15 * 60_000;
export const wantedAt = (now: number): Good =>
  GOODS[Math.floor(now / WANTED_MS) % GOODS.length].good;

/** A number for a run started now: the time, moved on by a moment to name what is wanted. */
function runNumber(now: number): bigint {
  const [time, goods] = [BigInt(now), BigInt(GOODS.length)];
  return time + ((BigInt(wantedAt(now)) - (time % goods) + goods) % goods);
}

/** The oracle answers within a moment. After this long it is asked again. */
const ANSWER_MS = 2_000;
/** A room that has not begun by now never will, and anyone may call it off. */
const CALL_OFF_MS = (Number(START_SECONDS) + 5) * 1000;

/**
 * The most a price moves in a second, as a share of what a sale pays,
 * rounded up: the tide of plate, which swings widest, crosses from floor to
 * ceiling in one of its waves at the fastest.
 */
const PRICE_SWING_PERCENT =
  (100n * (PRICE_CEILING_BPS - PRICE_FLOOR_BPS) * (SLOTS_PER_SECOND / TICK_SLOTS)) /
    (PRICE_FLOOR_BPS * BigInt(TIDE_TICKS)) +
  1n;

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
/**
 * How long the way down waits for an errand. A later one still counts: it
 * can only land while the room is a lobby, so the run finds it as it starts.
 */
const ERRAND_WAIT_MS = 8_000;
/** How long a full room waits for the errand of whoever sat down last. */
const ERRAND_GRACE_MS = 4000;
/** How often a player alone at a door looks for an older room to wait in instead. */
const MEET_MS = 5000;

/** Whether a monster is the one that wakes once in a run of its dungeon. */
const MASTERS = new Set(Object.values(DUNGEONS).map((dungeon) => dungeon.kind));
export const isMaster = (kind: Kind) => MASTERS.has(kind);

/** Whether a monster stands on a tile. The Dragon fills the eight around his own as well. */
export function covers(monster: Monster, x: number, y: number): boolean {
  const girth = monster.kind === Kind.Dragon ? 1 : 0;
  return Math.abs(monster.x - x) <= girth && Math.abs(monster.y - y) <= girth;
}

/** How far into a run the gate opens, and how long it is from one call on the loans to the next. */
function gateSlots(room: RoomSize): number {
  return (runSlots(room) * Number(isLong(room) ? LONG_GATE_PERCENT : GATE_PERCENT)) / 100;
}
function callInSlots(room: RoomSize): number {
  return (runSlots(room) * Number(CALL_IN_PERCENT)) / 100;
}

/** How often a hero held off a tile by a monster leans into it again, in milliseconds. */
const LEAN_AGAIN_MS = 350;

/** What the end of a run took from the hero's purse before the rest came home. */
type Owed = {
  /** The loan with its interest. */
  loan: bigint;
  /** What the lash and the blade cost, owed like the loan. */
  arms: bigint;
  /** The toll at the gate. None for whoever did not walk out. */
  toll: bigint;
};

/** A loan and the interest it has gathered after this many slots. */
function grown(loan: bigint, slots: number): bigint {
  const interest =
    (loan * BigInt(Math.max(0, Math.floor(slots))) * INTEREST_BPS_PER_SECOND) /
    (10_000n * SLOTS_PER_SECOND);
  return loan + interest;
}

/** What the Usurer puts on the table: the terms of one loan, in HELLER. */
export type Offer = {
  amount: bigint;
  /** What lands in the purse once his fee is off. */
  paid: bigint;
  /** What the debt will have grown to when the gate opens. */
  owedAtGate: bigint;
  /** What a slime leaves is worth at par now, and with this loan. */
  drop: bigint;
  dropWithLoan: bigint;
};

/** What walking out through the gate comes to right now, in HELLER. */
export type WayOut = {
  /** What the Tollkeeper pays for what is still in the pouch. */
  loot: bigint;
  /** What the Tollkeeper takes: the room's toll, and never more than the hero made below. */
  toll: bigint;
  /** The room's toll, which is what he takes of a hero who made that much. */
  asked: bigint;
  debt: bigint;
  /** What the hero takes home. Below zero, it is what they are short. */
  home: bigint;
  /** The Usurer's cut of it, toward the debtor's contract. */
  cut: bigint;
};

type Tile = { x: number; y: number };

/** A use of a hero's ability, for the page to show: where from, which way and on which tiles. */
export type Cast = { hero: Hero; direction: Direction; from: Tile; tiles: Tile[] };

/** A chest's lock takes this long, and a try at its contents that came too soon waits this long. */
const CHEST_MS = Number(CHEST_SLOTS) * MS_PER_SLOT;
const LOOT_RETRY_MS = 150;

/** What the program says to an action that was fine but for when it came. */
const MISTIMED: number[] = [PAWNISHED_ERROR__TOO_SOON, PAWNISHED_ERROR__OLD_ACTION];
/** The chain has taken note of an ability well within this time. */
const ABILITY_ECHO_MS = 500;

/**
 * One run as the player lives it: opening it on Solana or waiting at its
 * door for others, playing it on the rollup and bringing it home. `run`,
 * `monsters`, `player` and `party` are what the chain says; `hero` is where
 * the player sees themselves, which is one or two steps ahead of it.
 */
export class Session {
  stage: Stage = "idle";
  /** One line for the player about what is going on. */
  note = "";
  /**
   * Settles once the Exchange has last been read, well or not. A ticket on
   * offer stays in its wallet, so what is worn into a run waits for it.
   */
  private browsed?: Promise<void>;

  /** Tells the player something that needs no answer, for a few seconds. */
  say(line: string): void {
    this.note = line;
    // Unless something else has been said since.
    setTimeout(() => this.note === line && (this.note = ""), SAID_MS);
  }
  /** The run being gone down to, as Solana had it when its lobby closed. */
  heading?: Run;
  run?: Run;
  monsters?: Monsters;
  player?: PlayerState;
  /** Everyone in the run, ourselves included, in seat order. */
  party: PlayerState[] = [];
  /** The map the run is played on, by name, and its floor. Known once the run has begun. */
  map?: Drawn;
  floor?: Floor;
  hero = { x: 0, y: 0 };
  facing = Direction.Down;
  /** The hero the next run is played with. */
  chosen = Hero.Garrick;
  /** The HELLER in the player's wallet, once it has been counted. */
  pocket?: bigint;
  /** What the wallet has bought from the Merchant in town and not used up. */
  bag: Bag = EMPTY_BAG;
  /** What the last run paid back into the wallet, once it is closed. */
  broughtHome?: bigint;
  /**
   * What the Usurer and the gate took as the hero walked out: the loan with
   * its interest, the arm's blows and the toll. Nothing for one who fell.
   */
  paid?: Owed;
  /** What the Usurer took first from a hero who fell or was shut in: the loan, its interest and the arm's blows. */
  owedBelow?: bigint;
  /** How the wallet's debtors stand with the Usurer, in the order of `Hero`. */
  standings?: Standing[];
  /** The signature of the transaction that paid the last run out on Solana, once it is in. */
  payout?: string;
  /** His cut of the last run, which went toward the debtor's contract. */
  cut?: bigint;
  /** The pawn ticket the last run left in the wallet: its mint and what it is for. */
  ticket?: { mint: Address; gear: Ticket["gear"] };
  /** The pawn tickets in the wallet, and the kinds it held once and has sold or scrapped. */
  tickets: Ticket[] = [];
  once: Ticket["gear"][] = [];
  /** What is offered on the Pawn Exchange, and what it remembers of its sales. */
  lots: Lot[] = [];
  /** Every wallet's record, as last read. */
  records: WalletRecord[] = [];
  trade: Trade = { sales: [], lastPrice: [] };
  /** Set while a listing or a sale is on its way. */
  trading = false;
  /**
   * What the player has picked to wear, by slot: a ticket's mint, or null
   * for nothing. Left alone, a slot takes the first ticket that fits it.
   */
  private picked: (Address | null | undefined)[] = [undefined, undefined, undefined];

  private readonly solana = createSolanaRpc(SOLANA);
  /** What wallets call themselves. */
  readonly names = new Names(this.solana);
  /** What each good stood at when the player's last run ended, a piece. */
  closes?: bigint[];
  /** What came over from the guest's wallet when the player last signed in. */
  broughtOver?: { heller: bigint; tickets: number; debtors: number; wares: boolean };
  private rollup?: Rollup;
  /** Where the run's accounts are. `players` is everyone's, in seat order. */
  private at?: { run: Address; monsters: Address; player: Address; players: Address[] };
  /** What the Usurer asked of this player for the run, if they took an errand. */
  errand?: Sealed;
  /**
   * What the errand paid back of the toll once the run was settled: nothing
   * if it was left undone, and no answer if it was never counted.
   */
  errandBack?: bigint;
  /**
   * Set when the payout has to wait for the errand, which is still out on
   * the private rollup. The crank pays it out once it may.
   */
  paysLater = false;
  private beat?: ReturnType<typeof setInterval>;
  /** Set while a bounty is on its way, so that one press is one bounty. */
  private pledging = false;
  /** The number of our last step or swing. */
  private action = 0;
  /** When the hero may act again, on the page's clock. */
  private readyAt = 0;
  private underway = 0;
  private astray = false;
  /** The tile a monster had taken before the hero's step got there. The scene shows it once. */
  bumped?: { x: number; y: number };
  /** A tile the hero tried to step onto and a monster stood on, for the scene to show, and when. */
  leaned?: { x: number; y: number };
  /** Whether a Safeback's shell has turned one of the hero's blows aside. */
  shrugged = false;
  /** The seat of the rival a bounty is aimed at, until it is put or called off. The scene rings them. */
  aimedAt?: number;
  private leanedAt = 0;
  /** Whether a payment at the Usurer's stall is on its way. */
  private paying = false;
  /** Repayments shown as made that are still to go out. */
  private dues: { hero: Hero; sum: bigint }[] = [];
  /** What is picked off the Merchant's shelf in town and not yet sent, and whether a purchase is on its way. */
  private readonly basket: Stock[] = [];
  private stocking = false;
  /** The chest the hero has set to work on, with the moment and their health then. */
  private picking?: { chest: Chest; since: number; health: number };
  /** Until when a use of the ability is taken as sent, before the chain says so itself. */
  private abilitySent = 0;
  private ticksSent = 0;
  /** Set while the end of the run is being checked and carried out, so that it happens once. */
  private closing?: Promise<void>;
  /** The last wave of the tide in which we asked the oracle for a mark. */
  private waveAsked = 0;
  private signing = false;
  /** Throws of coins that were sent and have not landed yet. */
  private throwing = 0;

  /** The wallet the player brought. A guest has none, and the page's key stands in. */
  private own?: TransactionModifyingSigner;
  /**
   * The wallet that owns the hero the page plays: the purse comes out of it
   * and the run pays into it. That is our wallet, except in a run the page
   * came back to without it: playing on takes only the page's key.
   */
  private owner: Address;

  /**
   * `key` is the page's own key. It plays the hero, so that no wallet is
   * asked at every step, and it stands in as the wallet of a guest.
   */
  constructor(
    private readonly key: KeyPairSigner,
    private readonly sponsor: Sponsor,
    private readonly heller: Heller,
    private readonly memory: Memory,
    private readonly floorOf: (map: Drawn) => Floor,
  ) {
    this.owner = key.address;
  }

  /** The wallet whose coin is at stake: the guest's, or the one the player brought. */
  wallet(): Address {
    return (this.own ?? this.key).address;
  }

  /** The wallet the player brought, if they are not a guest. */
  connected(): Address | undefined {
    return this.own?.address;
  }

  /** Whether the wallet can be changed now: only between runs. */
  canChangeWallet(): boolean {
    return this.stage === "idle" || this.stage === "over";
  }

  /**
   * Plays for the player's own wallet from here on, or as a guest again.
   * What the guest holds goes along to a wallet of their own, and a wallet
   * that has never held a coin is fronted its first purse there and then.
   */
  async use(wallet?: TransactionModifyingSigner): Promise<void> {
    if (!this.canChangeWallet()) return;
    this.own = wallet;
    this.owner = (wallet ?? this.key).address;
    this.pocket = this.standings = this.broughtOver = undefined;
    if (wallet) {
      // The name is looked up while the guest's coins come over: neither waits on the other.
      await Promise.all([
        this.bringOver(wallet.address).catch(console.warn),
        this.names.learn([wallet.address]).catch(console.warn),
      ]);
    }
    const held = await this.count().catch(() => undefined);
    if (wallet && held === 0n) {
      // The faucet asks nothing of the wallet, so the wallet is not asked to sign.
      const { sponsor } = this;
      await this.heller
        .claim(sponsor.signer, this.owner)
        .then((fronted) => sponsor.send([fronted]))
        .then(() => this.count())
        .catch(console.warn);
    }
  }

  /**
   * Moves the guest's HELLER and pawn tickets to the wallet the player
   * signed in with. The guest's own key signs for it and the team pays. A
   * ticket that is on offer or still worn in a run stays behind.
   */
  private async bringOver(to: Address): Promise<void> {
    const { key: guest, sponsor } = this;
    const payer = sponsor.signer;
    // A pawn ticket still waiting on a debtor is written out first, so that it comes along.
    const book = await standings(this.solana, guest.address);
    await Promise.allSettled(
      book.map(async ({ ticket }, hero) => {
        if (!ticket) return;
        const written = await writeTicket(payer, guest.address, hero, ticket);
        await sponsor.send([written.instruction]);
      }),
    );
    const [held, tickets, bag] = await Promise.all([
      this.heller.held(guest.address),
      ticketsOf(this.solana, guest.address),
      findBagPda({ wallet: guest.address }).then(([address]) =>
        fetchMaybeBag(this.solana, address, { commitment: "confirmed" }),
      ),
    ]);
    // What was paid on a debtor went to the vault, and counts for the same debtor there.
    const paidOn = book.flatMap(({ repaid }, hero) => (repaid > 0n ? [hero as Hero] : []));
    const packed = bag.exists && [...bag.data.potions, ...bag.data.wares].some((n) => n > 0);
    if (held === 0n && tickets.held.length === 0 && paidOn.length === 0 && !packed) return;
    const coins = async () =>
      sponsor.send([
        await getCarryHellerInstructionAsync({
          payer,
          guest,
          wallet: to,
          mint: this.heller.mint,
          guestHeller: await this.heller.accountOf(guest.address),
        }),
      ]);
    const debtor = async (hero: Hero) =>
      sponsor.send([
        getCarryDebtorInstruction({
          payer,
          guest,
          wallet: to,
          guestContract: await contractOf(guest.address, hero),
          contract: await contractOf(to, hero),
          hero,
        }),
      ]);
    const bagged = async () =>
      sponsor.send([
        await getCarryBagInstructionAsync({
          payer,
          guest,
          wallet: to,
          guestBag: bag.address,
        }),
      ]);
    const ticket = async ({ mint, wearer, held }: (typeof tickets.held)[number]) =>
      sponsor.send([
        await getCarryTicketInstructionAsync({
          payer,
          guest,
          wallet: to,
          mint,
          wearer,
          ticket: held,
          ticketProgram: TOKEN_2022,
        }),
      ]);
    // One to a transaction: one that cannot go must not hold back the rest.
    const went = async (moves: Promise<unknown>[]) =>
      (await Promise.allSettled(moves)).filter(({ status }) => status === "fulfilled").length;
    const [coinsWent, debtors, bagWent, carried] = await Promise.all([
      went(held > 0n ? [coins()] : []),
      went(paidOn.map(debtor)),
      went(packed ? [bagged()] : []),
      went(tickets.held.map(ticket)),
    ]);
    const heller = coinsWent > 0 ? held : 0n;
    if (heller > 0n || debtors > 0 || bagWent > 0 || carried > 0) {
      this.broughtOver = { heller, tickets: carried, debtors, wares: bagWent > 0 };
    }
  }

  /** What the player is called: the name their wallet took, or the one it was given. */
  name(): string {
    return this.own ? this.names.of(this.owner) : nameless(this.key.address, true);
  }

  /** What someone in the room is called. */
  nameOf(player: PlayerState): string {
    return player.wallet === this.owner ? this.name() : this.names.of(player.wallet);
  }

  /** Takes a name for the player's wallet. A guest has none to take one for. */
  async rename(name: string): Promise<void> {
    const { own } = this;
    if (!own) return;
    // Their own name in other letters is the same name to the program.
    const same = this.name().toLowerCase() === name.toLowerCase();
    if (same) throw new Taken("You have that name already.");
    if (await this.names.isTaken(name)) throw new Taken();
    await this.pay(async ({ payer, wallet }) => [await this.names.take(payer, wallet, name)]);
    this.names.note(own.address, name);
  }

  /**
   * Goes down alone, or to the door of a room for more: one that is waiting
   * for players if there is any, a new one otherwise.
   */
  async enter(room: RoomSize, dungeon: Dungeon): Promise<void> {
    await this.setOut(async () => {
      if (room !== RoomSize.Solo) {
        this.note = "Looking for an open room…";
        const since = Date.now() / 1000 - LOBBY_PATIENCE_SECONDS;
        const open = await openLobby(this.solana, room, dungeon, PURSE, since);
        if (open && (await this.sit(open))) return this.wait(open);
      }
      await this.open(room, dungeon);
    });
  }

  /**
   * Goes to the door of a room someone sent an invitation to. The address
   * comes from a link, so it is only followed to a lobby of ours with the
   * purse this page stakes.
   */
  async join(run: Address): Promise<void> {
    await this.setOut(async () => {
      const lobby = asLobby(await this.atHome(run));
      if (lobby?.purse !== PURSE || !(await this.sit(run))) {
        throw new Error("That room is full or has already gone down.");
      }
      await this.wait(run);
    });
  }

  /** What comes before any run: the last one is brought home and the wallet holds a purse. */
  private async setOut(onward: () => Promise<void>): Promise<void> {
    if (this.stage !== "idle" && this.stage !== "over") return;
    this.stage = "entering";
    await this.attempt(async () => {
      // A run that broke off has to be brought home before the next one.
      if (await this.pickUp()) return;
      if ((await this.count()) < PURSE) {
        this.note = "The Usurer fronts you a purse…";
        // Only the house pays for the faucet, so this never falls to the wallet.
        const { sponsor } = this;
        await sponsor.send([await this.heller.claim(sponsor.signer, this.owner)]);
        await this.count();
      }
      await onward();
    });
  }

  /** Opens a room. Alone it goes down at once, otherwise it waits for the others. */
  private async open(room: RoomSize, dungeon: Dungeon): Promise<void> {
    const alone = room === RoomSize.Solo;
    this.note = alone ? `Opening ${DUNGEONS[dungeon].name}…` : "Opening a room…";
    const runId = runNumber(Date.now());
    const [region, [run], walletHeller, contract] = await Promise.all([
      nearestRegion(),
      findRunPda({ wallet: this.owner, runId }),
      this.heller.accountOf(this.owner),
      contractOf(this.owner, this.chosen),
      this.browsed,
    ]);
    // Remembered first: the page may be closed while the transaction is on its way.
    this.memory.set({ run, owner: this.owner });
    // The one thing the wallet signs: it puts down the purse and names the key that plays.
    const worn = this.worn();
    const create = async ({ payer, wallet }: Signers) =>
      showing(
        await getCreateRunInstructionAsync({
          payer,
          wallet,
          runId,
          room,
          dungeon,
          region,
          purse: PURSE,
          hero: this.chosen,
          session: this.key.address,
          mint: this.heller.mint,
          walletHeller,
          contract,
        }),
        worn,
      );
    // The lobby is opened apart. A wallet is shown a transaction of its
    // own, small and with nothing in it but its purse, and the errand that
    // is taken next needs the seat to be there.
    await this.pay(async (signers) => [await create(signers)]);
    await this.locate(run);
    // The errand is taken in a transaction of its own, alone as in a lobby:
    // beside the send-off it does not fit for every wallet, and one that
    // does not fit is only found out after a long wait.
    await this.takeErrand();
    if (!alone) return this.wait(run);
    await this.pay(({ payer }) => this.sendOff(payer));
    await this.play(run);
  }

  /** What takes this player's errand in a lobby and sends it to the private rollup. */
  private async errandFor(payer: TransactionSigner): Promise<Instruction[]> {
    const { run, player } = this.at!;
    return takeErrand(payer, run, player, this.owner);
  }

  /**
   * Takes an errand from the Usurer while the room waits. The team pays for
   * it as it paid for the seat. An errand is a bonus: if the room went down
   * in that moment, or the team is not paying, the player goes without, and
   * a slow one is not waited for.
   */
  private async takeErrand(): Promise<void> {
    const taking = this.errandFor(this.sponsor.signer)
      .then((instructions) => this.sponsor.send(instructions))
      .catch((error) => console.warn("no errand this run:", error));
    await Promise.race([taking, sleep(ERRAND_WAIT_MS)]);
  }

  /** Takes a seat in a lobby. False if there was none left to take. */
  private async sit(run: Address): Promise<boolean> {
    this.note = "Taking a seat…";
    this.memory.set({ run, owner: this.owner });
    const walletHeller = await this.heller.accountOf(this.owner);
    const contract = await contractOf(this.owner, this.chosen);
    await this.browsed;
    const worn = this.worn();
    try {
      await this.pay(async ({ payer, wallet }) => [
        showing(
          await getJoinRunInstructionAsync({
            payer,
            wallet,
            run,
            walletHeller,
            contract,
            hero: this.chosen,
            purse: PURSE,
            session: this.key.address,
          }),
          worn,
        ),
      ]);
    } catch (error) {
      // Full, gone down or closed in the meantime, unless the seat was taken after all.
      const lobby = await this.atHome(run);
      if (lobby.exists && seated(decodeRun(lobby).data).includes(this.owner)) return true;
      console.warn(error);
      this.memory.set(null);
      return false;
    }
    await this.locate(run);
    await this.takeErrand();
    return true;
  }

  /**
   * Stands at the door of a lobby until the room goes down or the player
   * gives up the seat. A full room goes down by itself.
   */
  private async wait(run: Address): Promise<void> {
    await this.locate(run);
    // The purse is on the table now, and out of the wallet.
    await this.count();
    this.stage = "waiting";
    this.note = "";
    let fullSince: number | undefined;
    let lookAgain = Date.now() + MEET_MS;
    while (this.stage === "waiting") {
      const account = await this.atHome(run);
      if (this.stage !== "waiting") return;
      if (account.exists && account.programAddress !== PAWNISHED_PROGRAM_ADDRESS) {
        return this.play(run);
      }
      const lobby = asLobby(account);
      if (!lobby || !seated(lobby).includes(this.owner)) return this.turnBack();
      this.run = lobby;

      const here = seated(lobby).length;
      const stale = Date.now() / 1000 > Number(lobby.openedAt) + LOBBY_PATIENCE_SECONDS;
      const full = here === seatsOf(lobby.room);
      fullSince = full ? (fullSince ?? Date.now()) : undefined;
      if (full) {
        // Whoever took the last seat is still taking their errand. The room
        // waits a moment for it, and goes down without it after that.
        const waited = Date.now() - fullSince! >= ERRAND_GRACE_MS;
        if (waited || (await this.errandsTaken(run, lobby))) await this.start();
      } else if (here === 1 && stale) {
        if (await this.leaveLobby()) this.note = "Nobody came. Your purse is back in your wallet.";
      } else if (here === 1 && Date.now() >= lookAgain) {
        // Two who set out in the same moment each open a room. Whoever
        // opened theirs later goes over to the other.
        lookAgain = Date.now() + MEET_MS;
        const since = Date.now() / 1000 - LOBBY_PATIENCE_SECONDS;
        const older = await openLobby(this.solana, lobby.room, lobby.dungeon, PURSE, since);
        if (older && older !== run && this.stage === "waiting" && (await this.leaveLobby())) {
          this.stage = "entering";
          if (await this.sit(older)) return this.wait(older);
          return this.open(lobby.room, lobby.dungeon);
        }
      }
      await sleep(1000);
    }
  }

  /** Whether everyone seated in a lobby has taken their errand. */
  private async errandsTaken(run: Address, lobby: Run): Promise<boolean> {
    const errands = await Promise.all(seated(lobby).map((wallet) => errandOf(run, wallet)));
    const taken = await fetchEncodedAccounts(this.solana, errands, { commitment: "confirmed" });
    return taken.every((errand) => errand.exists);
  }

  /** Whether this player may send the room down now: the host at any time, anyone once it has waited. */
  canStart(): boolean {
    const { run } = this;
    if (this.stage !== "waiting" || !run || this.signing) return false;
    const waited = Date.now() / 1000 > Number(run.openedAt + LOBBY_SECONDS);
    return run.host === this.owner || waited;
  }

  /** Closes the lobby and sends the room down with whoever is there. */
  async start(): Promise<void> {
    if (this.signing || this.stage !== "waiting") return;
    this.signing = true;
    this.note = "";
    try {
      await this.pay(({ payer }) => this.sendOff(payer));
    } catch (error) {
      // If someone else was quicker, the next look at the lobby shows the room has gone.
      const quicker = error instanceof Refused && error.code === PAWNISHED_ERROR__ALREADY_STARTED;
      // By now the room may be on its way down all the same: then there is nothing to say.
      if (!quicker && this.stage === "waiting") this.note = inWords(error);
    } finally {
      this.signing = false;
    }
  }

  /** Closes our lobby and sends our own hero after the run to its rollup. */
  private async sendOff(payer: TransactionSigner): Promise<Instruction[]> {
    const { run, player } = this.at!;
    return [
      // Called by the key, for the wallet whose seat it plays.
      await getStartRunInstructionAsync({ payer, caller: this.key, player, run }),
      await getDelegatePlayerInstructionAsync({ payer, run, player }),
    ];
  }

  /** Gives the seat up and takes the purse back. Says whether that worked. */
  async leaveLobby(): Promise<boolean> {
    const lobby = this.run;
    if (this.signing || this.stage !== "waiting" || !lobby) return false;
    this.signing = true;
    const { run, player } = this.at!;
    try {
      const { rentPayer: playerRent, armLeft } = (await fetchPlayerState(this.solana, player)).data;
      const walletHeller = await this.heller.accountOf(this.owner);
      // Whoever brought an arm names it, and what they took of it goes back
      // in. It is looked up by who wears it: the wardrobe no longer offers a
      // ticket that sits in a lobby.
      const more = armLeft ? await armWornBy(this.solana, this.owner, player) : [];
      const leave = await getLeaveLobbyInstructionAsync({
        leaver: this.key,
        run,
        player,
        playerRent,
        runRent: lobby.rentPayer,
        walletHeller,
        bag: await this.bagOf(),
      });
      await this.pay(async () => [{ ...leave, accounts: [...leave.accounts, ...more] }]);
      await this.turnBack();
      return true;
    } catch (error) {
      // The room may have gone down in that moment, which the next look at the lobby shows.
      console.warn(error);
      return false;
    } finally {
      this.signing = false;
    }
  }

  /** Away from a door that is no longer ours. */
  private async turnBack(): Promise<void> {
    this.forget();
    this.run = undefined;
    this.stage = "idle";
    this.note = "";
    await this.count();
  }

  /**
   * The bots of the room, by the seat each fills, and whether it has
   * fallen. The last places before the Hoarder's and the hounds' are the
   * seats' own.
   */
  bots(): { seat: number; fell: boolean }[] {
    const { list = [], bounties = [] } = this.monsters ?? {};
    const first = list.length - 1 - MAX_HOUNDS - bounties.length;
    return list.flatMap((monster, index) =>
      monster.kind === Kind.Bot ? [{ seat: index - first, fell: monster.health <= 0 }] : [],
    );
  }

  /** How many players are at the door of the room the player waits at. */
  gathered(): number {
    return this.stage === "waiting" && this.run ? seated(this.run).length : 0;
  }

  /** The address of the room the player waits at, to invite someone to. */
  door(): Address | undefined {
    return this.stage === "waiting" ? this.at?.run : undefined;
  }

  /**
   * For when the page opens: counts the wallet's HELLER and picks up the run
   * the page was in before it was reloaded. A player who was in none goes to
   * the room they were invited to, if they came by an invitation.
   */
  async resume(invited?: Address): Promise<void> {
    if (this.stage !== "idle") return;
    this.stage = "entering";
    let free = false;
    await this.attempt(async () => {
      // A run that is on comes first. The wallet is counted beside it. The
      // Exchange is looked at by the square once it is drawn: the way in
      // never waits on it.
      const looked = this.count();
      looked.catch((error) => console.warn(error));
      if (await this.pickUp()) return;
      await looked;
      await this.collectTickets();
      this.stage = "idle";
      free = true;
    }, LOOKS);
    if (free && invited) await this.join(invited);
  }

  /** Looks into the wallet, and into the Usurer's book on its debtors. */
  private async count(): Promise<bigint> {
    const [held, book, tickets, bag] = await Promise.all([
      this.heller.held(this.owner),
      standings(this.solana, this.owner),
      // What is worn is a comfort: the wallet's count never waits on it.
      ticketsOf(this.solana, this.owner).catch(() => ({ held: this.tickets, once: this.once })),
      this.bagOf().then((address) =>
        fetchMaybeBag(this.solana, address, { commitment: "confirmed" }),
      ),
    ]);
    [this.standings, this.tickets, this.once] = [book, tickets.held, tickets.once];
    this.bag = bag.exists
      ? { potions: [...bag.data.potions], wares: [...bag.data.wares] }
      : EMPTY_BAG;
    return (this.pocket = held);
  }

  /**
   * The tickets that fit a slot and that no hero in another run still wears,
   * and the one of them the hero wears into the next run.
   */
  wardrobe(slot: Slot): { fits: Ticket[]; wears?: Ticket } {
    // What is on the Exchange stays out of a run: its buyer could not wear it meanwhile.
    // Nor does an arm with nothing left in it go anywhere.
    const fits = this.tickets.filter(
      (ticket) =>
        GEAR[ticket.gear].slot === slot &&
        !ticket.worn &&
        !this.lotOf(ticket) &&
        ticket.charges?.left !== 0,
    );
    const picked = this.picked[slot];
    const wears =
      picked === null ? undefined : (fits.find(({ mint }) => mint === picked) ?? fits[0]);
    return { fits, wears };
  }

  /** The wallet's own lot for a ticket, if it is on the Exchange. */
  lotOf(ticket: Ticket): Lot | undefined {
    return this.lots.find((lot) => lot.mint === ticket.mint && this.isMine(lot));
  }

  /** Whether a lot is the wallet's own. */
  isMine(lot: Lot): boolean {
    return lot.seller === this.owner;
  }

  /** Reads every wallet's record, for the rankings in the Pawn Book. */
  async readRecords(): Promise<void> {
    this.records = await records(this.solana);
  }

  /** The wallet's own record, once it has a run behind it. */
  record(): WalletRecord | undefined {
    return this.records.find((record) => record.wallet === this.owner);
  }

  /** Whether a wallet is the player's own. */
  isMe(wallet: Address): boolean {
    return wallet === this.owner;
  }

  /** Looks at the Pawn Exchange: what is offered and what was sold last. */
  async browse(): Promise<void> {
    // The wallet is counted too: a sale pays a seller who was not there for it.
    const read = Promise.all([lots(this.solana), trade(this.solana), this.count()]);
    this.browsed = read.then(
      () => {},
      () => {},
    );
    [this.lots, this.trade] = await read;
    // Who offers what is said by name. A name that cannot be read is no reason to show nothing.
    await this.names.learn(this.lots.map(({ seller }) => seller)).catch(console.warn);
  }

  /** Offers a ticket of the wallet's on the Exchange. `price` is what the buyer pays. */
  listTicket(ticket: Ticket, price: bigint): Promise<void> {
    return this.deal(({ payer, wallet }) => list(payer, wallet, ticket, price));
  }

  /** Takes the wallet's own lot down. */
  takeDown(lot: Lot): Promise<void> {
    return this.deal(async ({ wallet }) => cancel(wallet, lot));
  }

  /** Sells an arm with nothing left in it to the Merchant. */
  scrapTicket(ticket: Ticket): Promise<void> {
    return this.deal(async ({ wallet }) =>
      scrap(wallet, ticket, await this.heller.accountOf(this.owner)),
    );
  }

  /** Buys what someone offers, at the price shown. */
  async buyTicket(lot: Lot): Promise<void> {
    await this.deal(async ({ payer, wallet }) =>
      buy(payer, wallet, lot, this.heller.mint, await this.heller.accountOf(this.owner)),
    );
    const gone = !this.lots.some(({ listing }) => listing === lot.listing);
    if (this.note && gone) this.note = "Someone else was quicker. That one is gone.";
  }

  /** One thing done on the Exchange, signed by the wallet, and a fresh look at both afterwards. */
  private async deal(build: (signers: Signers) => Promise<Instruction>): Promise<void> {
    if (!this.canChoose() || this.trading) return;
    this.trading = true;
    try {
      await this.pay(async (signers) => [await build(signers)]);
    } catch (error) {
      console.error(error);
      this.note = inWords(error);
    }
    // Refused or not, the Exchange may look different by now.
    await this.browse().catch(console.error);
    this.trading = false;
  }

  /** Puts on the next thing that fits a slot, and after the last of them nothing. */
  change(slot: Slot): void {
    const { fits, wears } = this.wardrobe(slot);
    const next = wears ? fits[fits.indexOf(wears) + 1] : fits[0];
    this.picked[slot] = next?.mint ?? null;
  }

  /** The tickets shown at the door of a run, to wear what they are for. */
  private worn(): Ticket[] {
    return ([0, 1, 2] as const).flatMap((slot) => this.wardrobe(slot).wears ?? []);
  }

  /**
   * Has the pawn tickets written out that wait on the wallet's contracts.
   * A payout never waits for one, so one that could not be written stays
   * there, and is tried again the next time the wallet is looked into.
   */
  private async collectTickets(): Promise<void> {
    let written = false;
    for (const [hero, standing] of (this.standings ?? []).entries()) {
      if (!standing.ticket) continue;
      const due = standing.ticket;
      let mint: Address | undefined;
      await this.pay(async ({ payer }) => {
        const ticket = await writeTicket(payer, this.owner, hero, due);
        mint = ticket.mint;
        return [ticket.instruction];
      }).then(
        () => {
          if (mint && due.gear !== Gear.None) this.ticket = { mint, gear: due.gear };
          standing.ticket = undefined;
          written = true;
        },
        (error) => console.warn(error),
      );
    }
    // The wallet holds one more now, for the Pawn Book and the Exchange to show.
    if (written) await this.count().catch((error) => console.warn(error));
  }

  /** Where the wallet's bag is kept. */
  private async bagOf(): Promise<Address> {
    return (await findBagPda({ wallet: this.owner }))[0];
  }

  /** Whether the Merchant in town would sell one more of this: there is room for it, and the HELLER. */
  canStock({ potion, ware }: Stock): boolean {
    const [held, price] =
      potion !== undefined
        ? [this.bag.potions[potion], TOWN_POTION_PRICE]
        : [this.bag.wares[ware], TOWN_WARE_PRICES[ware]];
    return this.canChoose() && held < BAG_MOST && price <= (this.pocket ?? 0n);
  }

  /** Puts one of this into the bag as the page shows it, or takes it out again, with its price. */
  private shelve(good: Stock, by: 1 | -1): void {
    const add = (kind?: number) => (held: number, i: number) => (i === kind ? held + by : held);
    this.bag = {
      potions: this.bag.potions.map(add(good.potion)),
      wares: this.bag.wares.map(add(good.ware)),
    };
    const price = good.potion !== undefined ? TOWN_POTION_PRICE : TOWN_WARE_PRICES[good.ware];
    this.pocket = (this.pocket ?? 0n) - BigInt(by) * price;
  }

  /**
   * Buys one potion or ware from the Merchant in town, into the wallet's bag.
   * It shows as bought at once, since Solana takes a second to say so, and
   * what is picked meanwhile goes out together in the next purchase.
   */
  async stockUp(good: Stock): Promise<void> {
    if (!this.canStock(good)) return;
    this.shelve(good, 1);
    this.basket.push(good);
    if (this.stocking) return;
    this.stocking = true;
    while (this.basket.length > 0) {
      const goods = this.basket.splice(0);
      const [potions, wares] = [new Uint8Array(3), new Uint8Array(4)];
      for (const { potion, ware } of goods) {
        if (potion !== undefined) potions[potion] += 1;
        else wares[ware] += 1;
      }
      try {
        const walletHeller = await this.heller.accountOf(this.owner);
        await this.pay(async ({ payer, wallet }) => [
          await getStockUpInstructionAsync({ payer, wallet, walletHeller, potions, wares }),
        ]);
      } catch (error) {
        for (const refused of goods) this.shelve(refused, -1);
        console.error(error);
        this.note = inWords(error);
      }
    }
    this.stocking = false;
    await this.count().catch((error) => console.warn(error));
  }

  /**
   * Pays down the chosen debtor's contract at the Usurer's stall, out of the
   * wallet: no more than they owe, and no more than the wallet has. Like a
   * purchase it shows as paid at once, and what is paid meanwhile goes out
   * one payment after the other.
   */
  async repay(wanted: bigint): Promise<void> {
    const [hero, standing] = [this.chosen, this.standings?.[this.chosen]];
    if (!this.canChoose() || !standing) return;
    const held = this.pocket ?? 0n;
    const sum = [wanted, owing(standing), held].reduce((least, one) => (one < least ? one : least));
    if (sum <= 0n) return;
    standing.repaid += sum;
    this.pocket = held - sum;
    this.dues.push({ hero, sum });
    if (this.paying) return;
    this.paying = true;
    for (let due = this.dues.shift(); due; due = this.dues.shift()) {
      const { hero: debtor, sum: amount } = due;
      try {
        const [contract, walletHeller] = await Promise.all([
          contractOf(this.owner, debtor),
          this.heller.accountOf(this.owner),
        ]);
        await this.pay(async ({ wallet }) => [
          await getRepayInstructionAsync({ wallet, contract, walletHeller, amount }),
        ]);
      } catch (error) {
        // The count below puts the book and the wallet back to what Solana holds.
        this.dues.length = 0;
        console.error(error);
        this.note = inWords(error);
      }
    }
    this.paying = false;
    await this.count().catch((error) => console.warn(error));
  }

  /** Goes back into the remembered run. False if there is none, or it never came to be. */
  private async pickUp(): Promise<boolean> {
    const kept = this.memory.get();
    if (!kept) return false;
    this.note = "Back to your run…";
    if (!(await this.atHome(kept.run)).exists) {
      this.forget();
      this.note = "";
      return false;
    }
    this.owner = kept.owner;
    try {
      await this.play(kept.run);
    } catch (error) {
      // A run from before the program last changed cannot be read any more,
      // nor finished. It must not stand in the way of the next one.
      if (!isSolanaError(error, SOLANA_ERROR__ACCOUNTS__FAILED_TO_DECODE_ACCOUNT)) throw error;
      clearInterval(this.beat);
      this.forget();
      this.note = "Your last run was played by older rules and is lost.";
      return false;
    }
    return true;
  }

  /** Seconds until time is up and the hounds are loosed. */
  secondsLeft(): number {
    if (!this.run || !this.rollup || this.run.phase !== Phase.Running) return 0;
    const left = this.timeUpAt(this.run) - this.rollup.slot();
    return Math.max(0, left / Number(SLOTS_PER_SECOND));
  }

  /**
   * Seconds until the run ends, once time is up and the hounds are out.
   * Undefined before that.
   */
  overtimeLeft(): number | undefined {
    const { run, rollup } = this;
    if (!run || !rollup || run.phase !== Phase.Running) return undefined;
    if (rollup.slot() < this.timeUpAt(run)) return undefined;
    return Math.max(0, (Number(run.endsAtSlot) - rollup.slot()) / Number(SLOTS_PER_SECOND));
  }

  /** How many waves of his hounds the Usurer has loosed. */
  houndWaves(): number {
    return this.monsters?.hounds ?? 0;
  }

  /** How long the hero was below, in seconds: until they got out or fell, or till the run ended. */
  timeBelow(): number {
    const { run, player, monsters } = this;
    if (!run || !player || !monsters) return 0;
    const fell = monsters.fellAt[player.seat] * Number(TICK_SLOTS);
    const until = Number(player.leftAtSlot) || (fell ? beganAtSlot(run) + fell : 0);
    return ((until || Number(run.endsAtSlot)) - beganAtSlot(run)) / Number(SLOTS_PER_SECOND);
  }

  /** Whether the player is free to pick a debtor and a way down: no run on, no seat taken. */
  canChoose(): boolean {
    return this.stage === "idle" || this.stage === "over";
  }

  /** Where the run is kept, for anyone who wants to look it up. */
  get address(): Address | undefined {
    return this.at?.run;
  }

  /** Whether the hero is on the way down to a run. */
  goingDown(): boolean {
    return this.note === WALKING_DOWN;
  }

  /** Whether a wallet's own window is open, waiting for a yes. */
  confirming(): boolean {
    return this.sponsor.asking;
  }

  /** Whether a run is on screen: one being played, or one just ended and on its way home. */
  inRun(): boolean {
    // A run that was over when we found it is wrapped up from the square.
    return this.map !== undefined && (this.stage === "playing" || this.stage === "leaving");
  }

  /** Our health left, in tenths of a heart. */
  health(): number {
    return this.player ? this.healthOf(this.player) : this.fullHealth();
  }

  /** The health a hero has when unhurt: ours, or that of someone else in the run. */
  fullHealth(player = this.player): number {
    return DEBTORS[player?.hero ?? this.chosen].health;
  }

  /** The health someone in the run has left. */
  healthOf(player: PlayerState): number {
    const wounds = this.monsters?.damage[player.seat] ?? 0;
    return Math.max(0, this.fullHealth(player) - wounds);
  }

  /** Whether someone is still in the dungeon: neither fallen nor out through the gate. */
  isInside(player: PlayerState): boolean {
    return player.leftAtSlot === 0n && this.healthOf(player) > 0;
  }

  /** The other players of the run. */
  rivals(): PlayerState[] {
    return this.party.filter((player) => player.seat !== this.player?.seat);
  }

  /** The rival on a tile, if they are still in the dungeon. */
  rivalAt(x: number, y: number): PlayerState | undefined {
    return this.rivals().find((r) => r.x === x && r.y === y && this.isInside(r));
  }

  /** The seat of the hero who struck someone down, if that is how they fell. */
  slayerOf(player: PlayerState): number | undefined {
    const by = this.monsters?.slainBy[player.seat];
    return by && isSome(by) ? by.value : undefined;
  }

  /** Whether it was a rival who struck our hero down. */
  slain(): boolean {
    return !!this.player && this.slayerOf(this.player) !== undefined;
  }

  /** Whether our hero is out of a run that goes on for the others. */
  isWatching(): boolean {
    return this.stage === "playing" && !!this.player && !this.isInside(this.player);
  }

  /** The HELLER a Pinchbat holds of the hero's. They are theirs again when it dies. */
  stolen(): bigint {
    const { monsters, player } = this;
    return (monsters && player && monsters.stolen[player.seat]) || 0n;
  }

  /** What the Usurer took when the debt reached the red line. It settled the debt. */
  collected(): bigint {
    const { monsters, player } = this;
    return (monsters && player && monsters.collected[player.seat]) || 0n;
  }

  /** The collection fees his imps have taken of the hero. */
  fees(): bigint {
    const { monsters, player } = this;
    return (monsters && player && monsters.fees[player.seat]) || 0n;
  }

  /**
   * What the hero carries: the purse, what their kills paid and what is left
   * of a loan, less what the Usurer and his imps collected, what they
   * threw at him and what a Pinchbat has.
   */
  carried(): bigint {
    const { run, player } = this;
    if (!run || !player) return 0n;
    const fee = (player.borrowed * LOAN_FEE_PERCENT) / 100n;
    const gone = player.thrown + player.spent + player.pledged;
    const taken = this.collected() + this.fees() + this.stolen();
    return run.purse + player.heller + player.borrowed - fee - gone - taken;
  }

  /** What the hero owes the Usurer right now. */
  debt(): bigint {
    const { run, player, rollup } = this;
    return run && player && rollup ? this.debtAt(run, player, rollup.slot()) : 0n;
  }

  /**
   * Interest until the gate opens. From then on the debt doubles at every
   * call until time is up. What the lash and the blade have cost comes on
   * top and does not double. One the Usurer has collected is paid.
   */
  private debtAt(run: Run, player: PlayerState, slot: number): bigint {
    if (this.collected() > 0n) return 0n;
    const gate = this.gateOpensAt(run);
    const called = Math.max(0, Math.min(slot, this.timeUpAt(run)) - gate);
    const calls = Math.floor(called / callInSlots(run.room));
    const since = Math.min(slot, gate) - Number(player.borrowedAtSlot);
    return (grown(player.borrowed, since) << BigInt(calls)) + player.charged;
  }

  /**
   * The toll at a slot: it falls in a straight line from the gate's opening
   * until time is up, and climbs to the late fee while the hounds are out.
   */
  private tollAt(run: Run, slot: number): bigint {
    const share = run.room === RoomSize.Solo ? SOLO_TOLL_PERCENT : 100n;
    const ofPurse = (percent: bigint) => (run.purse * percent * share) / 10_000n;
    const [start, end] = [ofPurse(TOLL_START_PERCENT), ofPurse(TOLL_END_PERCENT)];
    const [gate, up, ends] = [this.gateOpensAt(run), this.timeUpAt(run), Number(run.endsAtSlot)];
    const at = Math.floor(slot);
    const late = ofPurse(LATE_TOLL_PERCENT);
    const toll =
      at <= up
        ? start - ((start - end) * BigInt(Math.max(at, gate) - gate)) / BigInt(up - gate)
        : end + ((late - end) * BigInt(Math.min(at, ends) - up)) / BigInt(ends - up);
    // The Tollkeeper takes less of whoever carries his token.
    const off = this.player?.wares[Ware.Token] ? TOKEN_PERCENT : 0n;
    return (toll * (100n - off)) / 100n;
  }

  /** Seconds until the gate opens. Zero once it is open. */
  gateOpensIn(): number {
    const { run, rollup } = this;
    if (!run || !rollup) return 0;
    return Math.max(0, (this.gateOpensAt(run) - rollup.slot()) / Number(SLOTS_PER_SECOND));
  }

  /** How long the gate has been open, in seconds. */
  gateOpenFor(): number {
    const { run, rollup } = this;
    if (!run || !rollup) return 0;
    return Math.max(0, (rollup.slot() - this.gateOpensAt(run)) / Number(SLOTS_PER_SECOND));
  }

  /** The Usurer's patience: what is left of the wait for the gate, from one down to nothing. */
  patience(): number {
    const { run } = this;
    if (!run) return 0;
    return (this.gateOpensIn() * Number(SLOTS_PER_SECOND)) / gateSlots(run.room);
  }

  /** What the heroes still inside owe the Usurer between them. The dungeon stirs with it. */
  roomOwes(): bigint {
    const everyone = this.player ? [this.player, ...this.rivals()] : [];
    const inside = everyone.filter((player) => this.isInside(player));
    return inside.reduce((owed, player) => owed + player.borrowed, 0n);
  }

  /** Whether an imp is out while the hero owes: it is after them, or soon will be. */
  dunned(): boolean {
    const { monsters, player } = this;
    if (!monsters || !player || player.borrowed === 0n || this.collected() > 0n) return false;
    return monsters.list.some((m) => m.health > 0 && m.kind === Kind.Imp);
  }

  /** The Hoarder, while one is about. */
  hoarder(): Monster | undefined {
    return this.monsters?.list.find((m) => m.health > 0 && m.kind === Kind.Hoarder);
  }

  /** The dungeon's master, while he is up, and how much of his health he has left, from one down. */
  master(): { monster: Monster; left: number } | undefined {
    const { run, monsters } = this;
    const monster = monsters?.list.find((m) => m.health > 0 && isMaster(m.kind));
    return run && monster && { monster, left: monster.health / masterHealth(run.room) };
  }

  /** Whether the dungeon's master still sleeps where the map has him lie: he has not been up in this run. */
  masterSleeps(): boolean {
    const { monsters } = this;
    return !!monsters && !monsters.list.some((m) => isMaster(m.kind));
  }

  /** Seconds until the dungeon's master wakes. Nothing once he has. */
  masterWakesIn(): number | undefined {
    const { run, monsters, rollup } = this;
    if (!run || !monsters?.masterAt || !rollup) return undefined;
    const ticks = monsters.masterAt - this.tickAt(run, rollup.slot());
    return Math.max(0, (ticks * Number(TICK_SLOTS)) / Number(SLOTS_PER_SECOND));
  }

  /** Whether the moon stands over the run, as the program has it. */
  moonIsUp(): boolean {
    const { run, monsters, rollup } = this;
    if (!run || !monsters?.moonAt || !rollup) return false;
    const tick = this.tickAt(run, rollup.slot());
    return tick >= monsters.moonAt && tick < monsters.moonAt + MOON_TICKS;
  }

  /**
   * What the Tollkeeper takes at `slot` of a hero who carries `carried`:
   * the room's toll, and never more than they made below. Their purse and
   * what the Usurer is owed are not his to touch.
   */
  private tollOf(run: Run, player: PlayerState, slot: number, carried: bigint): bigint {
    const [toll, made] = [
      this.tollAt(run, slot),
      carried - run.purse - this.debtAt(run, player, slot),
    ];
    // At most a share of what was made, as on the program.
    const most = (made * TOLL_CAP_PERCENT) / 100n;
    return made <= 0n ? 0n : most < toll ? most : toll;
  }

  /** What the hero would pay at the gate right now, with the pouch sold there. */
  toll(): bigint {
    const { run, player, rollup } = this;
    if (!run || !player || !rollup) return 0n;
    return this.tollOf(run, player, rollup.slot(), this.carried() + this.gateBid());
  }

  /** How long the Usurer leaves between two calls on his loans, in seconds. */
  callInEvery(): number {
    return this.run ? callInSlots(this.run.room) / Number(SLOTS_PER_SECOND) : 0;
  }

  /**
   * The part of the debt that doubles: the loan and its interest. What the
   * lash and the blade cost comes on top of it, and stays as it is.
   */
  loanOwed(): bigint {
    const debt = this.debt();
    return debt === 0n ? 0n : debt - this.player!.charged;
  }

  /** Seconds until the loan next doubles, if the Usurer calls again before time is up. */
  nextCallIn(): number | undefined {
    const { run, rollup } = this;
    if (!run || !rollup || this.loanOwed() === 0n) return undefined;
    const every = callInSlots(run.room);
    const since = rollup.slot() - this.gateOpensAt(run);
    const next = this.gateOpensAt(run) + (Math.floor(Math.max(0, since) / every) + 1) * every;
    return next <= this.timeUpAt(run)
      ? (next - rollup.slot()) / Number(SLOTS_PER_SECOND)
      : undefined;
  }

  /** Whether the Usurer is out for this hero: he has collected, and now comes in person. */
  hunted(): boolean {
    const { monsters, player } = this;
    const prey = monsters?.usurer.prey;
    return !!player && !!prey && isSome(prey) && prey.value === player.seat;
  }

  /** How often the hero can still throw coins in the Usurer's way in this chase. */
  throwsLeft(): number {
    return this.hunted() ? MAX_THROWS - this.monsters!.usurer.throws : 0;
  }

  /**
   * Throws coins in the way of the Usurer, who stops to pick them up. A
   * hunted hero hammers the key, so one throw does not wait for the last
   * to land: those on their way are counted instead.
   */
  throwCoins(): void {
    if (this.throwing >= this.throwsLeft() || this.health() === 0) return;
    // At the gate the way out is a key away, and what the Tollkeeper has
    // just said a hero leaves with is what they leave with.
    if (this.atGate()) return;
    this.throwing += 1;
    const { run, monsters, player } = this.at!;
    this.rollup!.send(getThrowCoinsInstruction({ session: this.key, run, monsters, player }))
      // If it did not land, the coins are still in the purse to throw again.
      .catch((error) => console.warn(error))
      .finally(() => (this.throwing -= 1));
  }

  /** Whether the hero reels from a rival's blow or a bot's: they can walk, but not swing. */
  reeling(): boolean {
    const { monsters, player } = this;
    return !!monsters && !!player && monsters.ticks < monsters.reelingUntil[player.seat];
  }

  /** The HELLER on a hero's head, for whoever strikes them down. */
  bountyOn(player = this.player): bigint {
    return (player && this.monsters?.bounties[player.seat]) || 0n;
  }

  /** One bounty in this room. */
  bounty(): bigint {
    return ((this.run?.purse ?? 0n) * BOUNTY_PERCENT) / 100n;
  }

  /**
   * Whose head the hero would put a bounty on now: the nearest rival still
   * inside, or, once another hero has struck them down, that hero and
   * nobody else, once. Nobody in a duel, or when that head carries all a
   * room allows. A bot is no rival: bounties are between heroes. `why` says
   * what keeps the hero from it for now: a loan that is out, or too little
   * coin. Given a seat, only that rival is considered.
   */
  bountyTarget(
    seat?: number,
  ): { rival: PlayerState; avenges: boolean; why?: "owing" | "short" } | undefined {
    const { run, player } = this;
    if (this.stage !== "playing" || !run || !player || player.leftAtSlot > 0n) return undefined;
    if (seatsOf(run.room) <= 2) return undefined;
    const [sum, most] = [this.bounty(), (run.purse * BOUNTY_CAP_PERCENT) / 100n];
    const open = (rival: PlayerState) =>
      (seat === undefined || rival.seat === seat) &&
      this.isInside(rival) &&
      this.bountyOn(rival) + sum <= most;
    const avenges = this.health() <= 0;
    let rival: PlayerState | undefined;
    let purse = this.carried();
    if (!avenges) {
      const gap = (rival: PlayerState) =>
        Math.abs(rival.x - player.x) + Math.abs(rival.y - player.y);
      rival = this.rivals()
        .filter(open)
        .sort((a, b) => gap(a) - gap(b))[0];
    } else if (player.revenge === 0n) {
      const slayer = this.slayerOf(player);
      rival = this.rivals().find((rival) => rival.seat === slayer && open(rival));
      // The fallen keep a share of the purse at most, and it comes out of that.
      const share = (run.purse * KEPT_ON_DEATH_PERCENT) / 100n;
      if (purse > share) purse = share;
    }
    if (!rival) return undefined;
    const why = player.borrowed > 0n ? "owing" : purse < sum ? "short" : undefined;
    return { rival, avenges, why };
  }

  /**
   * Puts a bounty on the head of the rival in that seat. Nothing comes back
   * when it cannot be sent; otherwise the send, which fails if the program
   * turns it down.
   */
  placeBounty(seat: number): Promise<void> | undefined {
    const target = this.bountyTarget(seat);
    if (!target || target.why || this.pledging) return undefined;
    this.pledging = true;
    const { run, monsters, player, players } = this.at!;
    const rival = players[this.party.indexOf(target.rival)];
    return this.rollup!.send(
      getPlaceBountyInstruction({ session: this.key, run, monsters, player, rival }),
    ).finally(() => (this.pledging = false));
  }

  /** How long he will still be after them, in seconds. */
  chaseLeft(): number {
    return this.hunted()
      ? (this.monsters!.usurer.left * Number(TICK_SLOTS)) / Number(SLOTS_PER_SECOND)
      : 0;
  }

  /** Whether the hero stands in front of the gate, as the chain has them. */
  atGate(): boolean {
    const { player, floor } = this;
    return this.stage === "playing" && !!player && !!floor && floor.atGate(player.x, player.y);
  }

  /** What the Tollkeeper pays for the pouch as it is: less than the Merchant does. */
  gateBid(): bigint {
    const loot = this.player?.loot;
    if (!loot) return 0n;
    return GOODS.reduce((sum, { good }) => {
      const worth = (loot[good] * this.price(good)) / 10_000n;
      return sum + (worth * GATE_SALE_PERCENT) / 100n;
    }, 0n);
  }

  /** What leaving would come to, for a living hero at the open gate. */
  wayOut(): WayOut | undefined {
    const { run, player, rollup } = this;
    if (!run || !player || !rollup || !this.atGate() || this.health() === 0) return undefined;
    if (this.gateOpensIn() > 0 || player.leftAtSlot > 0n) return undefined;
    const [toll, debt, loot] = [this.toll(), this.debt(), this.gateBid()];
    const home = this.carried() + loot - debt - toll;
    const standing = this.standings?.[player.hero];
    const cut = standing ? cutOf(standing, home, run.purse) : 0n;
    return { loot, toll, asked: this.tollAt(run, rollup.slot()), debt, home, cut };
  }

  /**
   * What a hero who did not get out keeps of their purse, where that is
   * plain. With a debt open it is the Usurer's to count, and not said here.
   */
  keptBelow(): bigint | undefined {
    const { run, player } = this;
    if (!run || !player || this.debt() > 0n) return undefined;
    const share = (run.purse * KEPT_ON_DEATH_PERCENT) / 100n;
    const kept = this.carried() < share ? this.carried() : share;
    return kept > player.revenge ? kept - player.revenge : 0n;
  }

  /**
   * What a hero who is out takes home: what they carried through the gate,
   * less the toll and the debt of that moment, with what an errand done
   * gives back of the toll, and less the Usurer's cut. The payout has the
   * last word. This is the same sum by the same rules, known a moment sooner.
   */
  leftWith(): bigint {
    const { run, player } = this;
    if (!run || !player?.leftAtSlot) return 0n;
    const slot = Number(player.leftAtSlot);
    const toll = this.tollOf(run, player, slot, this.carried());
    const paid = this.carried() - this.debtAt(run, player, slot) - toll;
    const home = paid + this.tollBack(run, player, paid, toll);
    const standing = this.standings?.[player.hero];
    return home - (standing ? cutOf(standing, home, run.purse) : 0n);
  }

  /** What the errand gives back of a toll to a hero who was paid `paid`, as the program reckons it. */
  private tollBack(run: Run, player: PlayerState, paid: bigint, toll: bigint): bigint {
    const job = this.errand?.job;
    if (job === undefined || paid <= 0n) return 0n;
    const done =
      job === Job.HalfAgain
        ? paid * 100n >= run.purse * ERRAND_PROFIT_PERCENT
        : deedsFor(job, run, player).done;
    if (!done) return 0n;
    // The part of a toll that is burned does not come back.
    const kept = toll - (toll * TOLL_BURN_PERCENT) / 100n;
    const most = refundCap(run);
    return kept < most ? kept : most;
  }

  /**
   * What the Usurer and the gate are owed as the run ends for the hero, as
   * the program has it: through the gate, at the moment they left; fallen or
   * shut in, at the tick they fell or the run's end, with no toll.
   */
  private owedAtTheEnd(run: Run, player: PlayerState, monsters: Monsters): Owed {
    const out = player.leftAtSlot > 0n;
    const fell = monsters.fellAt[player.seat];
    const at = out
      ? Number(player.leftAtSlot)
      : fell
        ? beganAtSlot(run) + fell * Number(TICK_SLOTS)
        : Number(run.endsAtSlot);
    const owed = this.debtAt(run, player, at);
    // What the lash and the blade cost is owed like the loan, and told apart from it.
    const arms = owed > 0n ? player.charged : 0n;
    const toll = out ? this.tollOf(run, player, at, this.carried()) : 0n;
    return { loan: owed - arms, arms, toll };
  }

  /** Sets what the end of the run took, for the story told of it. */
  private noteOwed(run: Run, player: PlayerState, monsters: Monsters): Owed {
    const owed = this.owedAtTheEnd(run, player, monsters);
    const out = player.leftAtSlot > 0n;
    this.paid = out ? owed : undefined;
    this.owedBelow = out ? undefined : owed.loan + owed.arms;
    return owed;
  }

  /**
   * The run's sums the moment it ends, by the rules the payout goes by, so
   * that its story need not wait for Solana. The payout has the last word,
   * and puts its own sums in their place.
   */
  private reckon(): void {
    const { run, player, monsters } = this;
    if (!run || !player || !monsters || run.endsAtSlot === 0n) return;
    // What was asked is known only to whoever read the errand.
    const job = this.errand?.job;
    const { loan, arms, toll } = this.noteOwed(run, player, monsters);
    const carried = this.carried();
    const owed = loan + arms;
    let home: bigint;
    if (player.leftAtSlot > 0n) {
      const paid = carried > owed + toll ? carried - owed - toll : 0n;
      const back = this.tollBack(run, player, paid, toll);
      this.errandBack = job === undefined ? undefined : back;
      home = paid + back;
    } else {
      const left = carried > owed ? carried - owed : 0n;
      const share = (run.purse * KEPT_ON_DEATH_PERCENT) / 100n;
      const kept = left < share ? left : share;
      this.errandBack = job === undefined ? undefined : 0n;
      home = kept > player.revenge ? kept - player.revenge : 0n;
    }
    const standing = this.standings?.[player.hero];
    this.cut = standing ? cutOf(standing, home, run.purse) : 0n;
    this.broughtHome = home - this.cut;
  }

  /** Pays the toll and the debt and walks out. The chain says when it is done: `leftAtSlot` is set. */
  walkOut(): void {
    const out = this.wayOut();
    if (this.signing || !out || out.home < 0n) return;
    this.signing = true;
    const { run, monsters, player } = this.at!;
    // Our clock and the rollup's can be a moment apart, so the toll a
    // second away is still a deal, whether it is falling or climbing, and
    // so is the price of dust as far as it can move in that second. A debt
    // that has doubled meanwhile is not.
    const before = this.rollup!.slot() - Number(SLOTS_PER_SECOND);
    const then = this.tollOf(this.run!, this.player!, before, this.carried() + out.loot);
    const apart = then > out.toll ? then - out.toll : out.toll - then;
    const slack = apart + (out.loot * PRICE_SWING_PERCENT) / 100n;
    const minHome = out.home > slack ? out.home - slack : 0n;
    // The gate wants the monsters level with the clock, so their tick goes first.
    this.rollup!.send(
      this.tick(),
      getLeaveRunInstruction({ session: this.key, run, monsters, player, minHome }),
    )
      // If the gate stays shut, it can be tried again.
      .catch((error) => console.warn(error))
      .finally(() => (this.signing = false));
  }

  /** The Merchant's price for a good right now, in hundredths of a percent of par. */
  price(good: Good): bigint {
    const { run, monsters, rollup } = this;
    if (!run || !monsters || !rollup) return 0n;
    return priceAt(monsters.markets[good], this.tickAt(run, rollup.slot()));
  }

  /** Whether a price is on its way up, looking a second ahead. */
  rising(good: Good): boolean {
    const { run, monsters, rollup } = this;
    if (!run || !monsters || !rollup) return false;
    const soon = rollup.slot() + Number(SLOTS_PER_SECOND);
    return priceAt(monsters.markets[good], this.tickAt(run, soon)) > this.price(good);
  }

  /**
   * Where the tide of a good turns to next, once the oracle has said so and
   * a few seconds before it does: how far it will have moved a wave on, in
   * hundredths of a percent of par.
   */
  turn(good: Good): bigint | undefined {
    const { run, monsters, rollup } = this;
    if (!run || !monsters || !rollup) return undefined;
    const tick = this.tickAt(run, rollup.slot());
    const ends = (Math.floor(tick / TIDE_TICKS) + 1) * TIDE_TICKS;
    if (ends - tick > TURN_NEWS_TICKS) return undefined;
    const market = monsters.markets[good];
    return tide(market, ends + TIDE_TICKS) - tide(market, ends);
  }

  /** The good this run is after: what leaves it, leaves more of it. */
  wanted(): Good | undefined {
    return this.run ? wantedIn(this.run.runId) : undefined;
  }

  /** What our hero has of a good in the pouch, at par. */
  holds(good: Good): bigint {
    return this.player?.loot[good] ?? 0n;
  }

  /** Whether the hero stands at the Merchant's stall, as the chain has them. */
  atMerchant(): boolean {
    const { player, floor } = this;
    return this.stage === "playing" && !!player && !!floor && floor.atMerchant(player.x, player.y);
  }

  /** What the Merchant pays for all our hero carries of a good right now, his fee taken off. */
  bid(good: Good): bigint {
    const { run, monsters, player, rollup } = this;
    const held = player?.loot[good] ?? 0n;
    if (!run || !monsters || !rollup || held === 0n) return 0n;
    const tick = this.tickAt(run, rollup.slot());
    const price = salePrice(monsters.markets[good], good, tick, held, run.purse);
    return (((held * price) / 10_000n) * (100n - MERCHANT_FEE_PERCENT)) / 100n;
  }

  /** What he pays for the whole pouch. */
  bidForAll(): bigint {
    return GOODS.reduce((sum, { good }) => sum + this.bid(good), 0n);
  }

  /** Sells one good to the Merchant, or with none named everything in the pouch. */
  sell(only?: Good): void {
    if (this.signing || !this.atMerchant() || this.health() === 0) return;
    const { run, monsters, player } = this.at!;
    const sales = GOODS.filter(({ good }) => only === undefined || good === only)
      .map(({ good }) => ({ good, paid: this.bid(good) }))
      .filter(({ paid }) => paid > 0n)
      // The price may have moved a little by the time the sale lands.
      .map(({ good, paid }) => ({
        good,
        minHeller: paid - (paid * PRICE_SWING_PERCENT) / 100n,
      }));
    if (sales.length === 0) return;
    this.signing = true;
    const sale = (of: (typeof sales)[number]) =>
      getSellLootInstruction({ session: this.key, run, monsters, player, ...of });
    this.rollup!.send(...sales.map(sale))
      // If he turns it down, it is all still in the pouch to try again.
      .catch((error) => console.warn(error))
      .finally(() => (this.signing = false));
  }

  /** What a ware costs in this room. */
  priceOf(ware: Ware): bigint {
    return ((this.run?.purse ?? 0n) * WARE_PRICES[ware]) / 100n;
  }

  /** Whether the hero stands at the stall with room for one more of a ware and the HELLER for it. */
  canBuy(ware: Ware): boolean {
    const { player } = this;
    if (!player || !this.atMerchant() || this.health() === 0) return false;
    const free = this.carried() - this.debt();
    return player.wares[ware] < WARE_LIMITS[ware] && this.priceOf(ware) <= free;
  }

  /** How many of a ware the hero carries. A writ is gone once it has stopped a blow. */
  carries(ware: Ware): number {
    const { monsters, player } = this;
    if (!monsters || !player) return 0;
    return ware === Ware.Writ ? Number(monsters.writs[player.seat]) : player.wares[ware];
  }

  /** Buys one of the Merchant's wares. */
  buy(ware: Ware): void {
    if (this.signing || !this.canBuy(ware)) return;
    this.signing = true;
    const { run, monsters, player } = this.at!;
    this.rollup!.send(getBuyWareInstruction({ session: this.key, run, monsters, player, ware }))
      .catch((error) => console.warn(error))
      .finally(() => (this.signing = false));
  }

  /** Whether no monster notices our hero just now, after a shade draught. */
  shaded(): boolean {
    const { monsters, player } = this;
    return !!monsters && !!player && monsters.ticks < monsters.shadedUntil[player.seat];
  }

  /**
   * Drinks a shade draught or throws a fire flask the way the hero faces.
   * Returns the tiles the flask burns, none for a draught, or undefined if
   * the hero has none or it would hit nothing but the wall in front of them.
   */
  useWare(ware: Ware.Flask | Ware.Shade): Tile[] | undefined {
    if (!this.canAct() || !this.carries(ware)) return undefined;
    const direction = this.facing;
    let burns: Tile[] = [];
    if (ware === Ware.Flask) {
      let [at, centre]: [Tile, Tile | undefined] = [this.hero, undefined];
      for (let flown = 0; flown < FLASK_FAR; flown++) {
        at = ahead(at.x, at.y, direction);
        if (this.floor!.isWall(at.x, at.y)) break;
        centre = at;
        if (this.monsterAt(at.x, at.y)) break;
      }
      if (!centre) return undefined;
      const around = [-1, 0, 1].flatMap((dy) =>
        [-1, 0, 1].map((dx) => ({ x: centre.x + dx, y: centre.y + dy })),
      );
      burns = around.filter(({ x, y }) => !this.floor!.isWall(x, y));
    }
    const { run, monsters, player } = this.at!;
    this.act(swingSlots(this.player!.hero), (number) => {
      const use = getUseWareInstruction({
        session: this.key,
        run,
        monsters,
        player,
        ware,
        direction,
        number,
      });
      return { ...use, accounts: [...use.accounts, ...this.players(AccountRole.READONLY)] };
    });
    return burns;
  }

  /** The arm the hero carries beside their own weapon, and what is left in it for this run. */
  arm(): { gear: Gear; left: number } | undefined {
    const gear = this.player?.worn[2] ?? Gear.None;
    return gear === Gear.None ? undefined : { gear, left: this.player!.armLeft };
  }

  /**
   * Looses a bolt, thrusts a pike or cracks the lash the way the hero faces,
   * or brings the hammer down where they stand. Returns the tile it ends on:
   * the first thing in its way, or as far as it goes. Undefined if the hero
   * has no arm with anything left in it, or only the blade, which is not
   * used by itself.
   */
  useArm(): Tile | undefined {
    const arm = this.arm();
    if (!arm || arm.left === 0 || arm.gear === Gear.Blade) return undefined;
    if (!this.canAct() || this.reeling()) return undefined;
    if (arm.gear === Gear.Lash && !this.canPay(LASH_PRICE)) {
      this.say("Nothing left to pay for a crack of the lash");
      return undefined;
    }
    const direction = this.facing;
    let at: Tile = this.hero;
    for (let flown = 0; flown < (ARM_FAR[arm.gear] ?? 0); flown++) {
      const next = ahead(at.x, at.y, direction);
      if (this.floor!.isWall(next.x, next.y)) break;
      at = next;
      if (this.monsterAt(at.x, at.y) || this.rivalAt(at.x, at.y)) break;
    }
    const { run, monsters, player } = this.at!;
    this.act(swingSlots(this.player!.hero), (number) => {
      const use = getUseArmInstruction({
        session: this.key,
        run,
        monsters,
        player,
        direction,
        number,
      });
      return { ...use, accounts: [...use.accounts, ...this.players(AccountRole.READONLY)] };
    });
    return at;
  }

  /**
   * What a slime killed now leaves a hero with this much at stake.
   * The monsters of a run have only so much to give, and every kill takes
   * its share of what is left.
   */
  private dropFor(stake: bigint): bigint {
    const { run, monsters } = this;
    if (!run || !monsters) return 0n;
    const drop = (of: bigint) => (of * SLIME_DROP_PERCENT) / 100n;
    const budget = BigInt(paidKills(run.room)) * drop(run.purse + LOAN_PURSES * run.purse);
    return (drop(stake) * monsters.lootLeft) / budget;
  }

  /**
   * The hero's fragments by the potion their colour brews, what a potion
   * takes of them and how many of each the hero may still drink. Each kind
   * is counted by itself, and a long run has room for one more healing.
   */
  fragments():
    { held: number[]; takes: number; potionsLeft: number[]; bottles: number[] } | undefined {
    const { player, run } = this;
    if (!player || !run) return undefined;
    const alchemist = player.hero === Hero.Oswin;
    const long = isLong(run.room);
    const most = (potion: number) =>
      (potion === Potion.Healing && long ? LONG_RUN_HEALS : MAX_POTIONS) +
      (alchemist ? ALCHEMIST_MORE_POTIONS : 0);
    return {
      held: [...player.fragments],
      takes: alchemist ? ALCHEMIST_BREW_FRAGMENTS : BREW_FRAGMENTS,
      potionsLeft: [...player.potions].map((drunk, potion) => most(potion) - drunk),
      bottles: [...player.bottles],
    };
  }

  /** Whether a potion can be brewed and would do any good. Nobody heals a whole hero. */
  canBrew(potion: Potion): boolean {
    const bag = this.fragments();
    const health = this.health();
    const inside = this.stage === "playing" && !this.player?.leftAtSlot && health > 0;
    const has = bag && (bag.held[potion] >= bag.takes || bag.bottles[potion] > 0);
    if (!has || !inside || bag.potionsLeft[potion] <= 0) return false;
    // Nor one that is still working.
    return potion === Potion.Healing ? health < this.fullHealth() : this.worksFor(potion) === 0;
  }

  /**
   * Brews a potion and drinks it, or drinks one brought from town where the
   * fragments are missing. The chain says when it is done: `player.potions` goes up.
   */
  brew(potion: Potion): void {
    if (this.signing || !this.canBrew(potion)) return;
    this.signing = true;
    const { run, monsters, player } = this.at!;
    const brew = getBrewPotionInstruction({ session: this.key, run, monsters, player, potion });
    this.rollup!.send({
      ...brew,
      accounts: [...brew.accounts, ...this.players(AccountRole.READONLY)],
    })
      // If it is turned down, what it would have taken is still there to try again.
      .catch((error) => console.warn(error))
      .finally(() => (this.signing = false));
  }

  /** Seconds a potion of haste or of strength still works, on our hero or on someone else's. */
  worksFor(potion: Potion.Haste | Potion.Strength, player = this.player): number {
    const { rollup } = this;
    if (!player || !rollup || !this.isInside(player)) return 0;
    const until = potion === Potion.Haste ? player.hastedUntilSlot : player.strongUntilSlot;
    return Math.max(0, (Number(until) - rollup.slot()) / Number(SLOTS_PER_SECOND));
  }

  /** The slots a step takes right now: fewer under haste, more with the hammer in hand. */
  stepSlots(): bigint {
    const slots = this.worksFor(Potion.Haste) > 0 ? HASTE_STEP_SLOTS : STEP_SLOTS;
    const arm = this.arm();
    const heavy = arm?.gear === Gear.Hammer && arm.left > 0;
    return heavy ? (slots * (100n + HAMMER_SLOW_PERCENT)) / 100n : slots;
  }

  /**
   * Whether the Brimstone Blade is in hand with a blow left in it, and a
   * way to pay for one: a hero with nothing left swings bare.
   */
  hasBlade(): boolean {
    const arm = this.arm();
    return arm?.gear === Gear.Blade && arm.left > 0 && this.canPay(BLADE_PRICE);
  }

  /**
   * Whether a blow that costs this much can be paid for. Before the Usurer
   * has collected it goes on the debt; after, it is paid at once.
   */
  canPay(price: bigint): boolean {
    return this.collected() === 0n || this.carried() >= price;
  }

  /** Whether the hero stands at one of the Usurer's stalls, as the chain has them. */
  atStall(): boolean {
    const { player, floor } = this;
    return this.stage === "playing" && !!player && !!floor && floor.atStall(player.x, player.y);
  }

  /** The loans the Usurer offers right now. None once the hero is in debt or the gate is open. */
  offers(): Offer[] {
    const { run, player, rollup } = this;
    if (!run || !player || !rollup || !this.atStall() || this.health() === 0) return [];
    const untilGate = this.gateOpensAt(run) - rollup.slot();
    if (player.borrowed > 0n || untilGate <= 0) return [];
    return [run.purse, LOAN_PURSES * run.purse].map((amount) => ({
      amount,
      paid: amount - (amount * LOAN_FEE_PERCENT) / 100n,
      owedAtGate: grown(amount, untilGate),
      drop: this.dropFor(run.purse),
      dropWithLoan: this.dropFor(run.purse + amount),
    }));
  }

  /** Signs for a loan. The chain says when it is done: `player.borrowed` is set. */
  borrow(amount: bigint): void {
    if (this.signing || !this.offers().some((offer) => offer.amount === amount)) return;
    this.signing = true;
    const { run, monsters, player } = this.at!;
    this.rollup!.send(getBorrowInstruction({ session: this.key, run, monsters, player, amount }))
      // If he turns it down, the offer is still on the table to ask again.
      .catch((error) => console.warn(error))
      .finally(() => (this.signing = false));
  }

  /** The chest on a tile, open or shut. Nothing walks through one. */
  chestAt(x: number, y: number): Chest | undefined {
    return this.monsters?.chests.find((chest) => chest.x === x && chest.y === y);
  }

  /** The shut chest the hero stands next to. */
  chest(): Chest | undefined {
    const { x, y } = this.hero;
    const beside = (chest: Chest) => Math.abs(chest.x - x) + Math.abs(chest.y - y) === 1;
    return this.monsters?.chests.find((chest) => !chest.open && beside(chest));
  }

  /**
   * Sets the hero to work on that chest, which keeps them busy until its
   * lock gives. Then they take what is in it, unless a blow has broken
   * their hold in the meantime. Returns the chest, or nothing if the hero
   * was not free to open one.
   */
  openChest(): Chest | undefined {
    const chest = this.chest();
    // One at a time: a second go would let go of the first.
    if (!chest || this.picks() || !this.canAct()) return undefined;
    const { run, monsters, player } = this.at!;
    const accounts = { session: this.key, run, monsters, player };
    const withPlayers = (instruction: Instruction) => ({
      ...instruction,
      accounts: [...instruction.accounts!, ...this.players(AccountRole.READONLY)],
    });
    this.act(CHEST_SLOTS, (number) =>
      withPlayers(getOpenChestInstruction({ ...accounts, number })),
    );
    const picking = { chest, since: performance.now(), health: this.health() };
    this.picking = picking;
    const loot = (triesLeft: number) => {
      // Not if a blow has broken the hold, or the chest is someone else's by now.
      if (this.picks() === undefined || this.picking !== picking) return;
      // The rollup's clock may be a moment behind the page's, so a try
      // that came too soon is made again.
      this.rollup?.send(withPlayers(getLootChestInstruction(accounts))).catch(() => {
        if (triesLeft > 0) setTimeout(loot, LOOT_RETRY_MS, triesLeft - 1);
        else if (this.picking === picking) this.picking = undefined;
      });
    };
    setTimeout(loot, CHEST_MS, 2);
    return chest;
  }

  /**
   * The chest the hero is working on and how far its lock has given, from
   * nought to one. Nothing once the chain shows it open, or a blow has
   * broken their hold.
   */
  picks(): { x: number; y: number; done: number } | undefined {
    const { picking } = this;
    if (!picking) return undefined;
    const { x, y } = picking.chest;
    const over = this.chestAt(x, y)?.open !== false || this.health() < picking.health;
    if (over || this.stage !== "playing") {
      this.picking = undefined;
      return undefined;
    }
    return { x, y, done: Math.min(1, (performance.now() - picking.since) / CHEST_MS) };
  }

  /** The tile Mags's false purse lies on, for as long as it fools the monsters. */
  lure(): Tile | undefined {
    const { run, monsters, rollup } = this;
    if (!run || !monsters || !rollup) return undefined;
    const { x, y, until } = monsters.lure;
    return until > this.tickAt(run, rollup.slot()) ? { x, y } : undefined;
  }

  /** Seconds until the hero's ability is ready again. */
  abilityRest(): number {
    const { player, rollup } = this;
    if (!player || !rollup) return 0;
    return Math.max(0, (Number(player.abilitySlot) - rollup.slot()) / Number(SLOTS_PER_SECOND));
  }

  /**
   * Uses the hero's ability the way they face, as the program would: see
   * its `use_ability`. Returns the tiles to show it on, or nothing if the
   * hero was not free to use it or it had nothing to work on.
   */
  useAbility(): Cast | undefined {
    const resting = this.abilityRest() > 0 || performance.now() < this.abilitySent;
    if (!this.canAct() || resting) return undefined;
    const { hero } = this.player!;
    const [from, direction] = [this.hero, this.facing];
    // The tiles ahead in a line, as far as the wall lets them go.
    const line = (reach: number) => {
      const tiles: Tile[] = [];
      for (let at = ahead(from.x, from.y, direction); tiles.length < reach;) {
        if (this.floor!.isWall(at.x, at.y)) break;
        tiles.push(at);
        at = ahead(at.x, at.y, direction);
      }
      return tiles;
    };
    // Where a run of so many tiles ends: at a wall, a chest or a monster.
    const dash = (tiles: number) => {
      let at = from;
      for (let left = tiles; left > 0; left--) {
        const to = ahead(at.x, at.y, direction);
        if (this.isSolid(to.x, to.y) || this.monsterAt(to.x, to.y)) break;
        at = to;
      }
      return at;
    };
    const monsterIn = (tiles: Tile[]) => tiles.find(({ x, y }) => this.monsterAt(x, y));

    let tiles: Tile[];
    switch (hero) {
      case Hero.Garrick:
      case Hero.Pell:
      case Hero.Kestrel:
        tiles = [from];
        break;
      case Hero.Wren:
        tiles = [(this.hero = dash(DASH_TILES))];
        break;
      case Hero.Oswin: {
        const flight = line(FROST_FAR);
        tiles = [monsterIn(flight) ?? flight[flight.length - 1]];
        break;
      }
      case Hero.Brannoc:
        tiles = line(CRACK_REACH);
        break;
      case Hero.Sylvae:
        tiles = [monsterIn(line(SNARE_REACH))!];
        break;
      case Hero.Mags: {
        const purse = dash(PURSE_FAR);
        tiles = purse === from ? [] : [purse];
        break;
      }
    }
    // The program would turn down one that has nothing to work on.
    if (!tiles[0]) return undefined;

    const { run, monsters, player } = this.at!;
    this.abilitySent = performance.now() + ABILITY_ECHO_MS;
    this.act(swingSlots(hero), (number) => {
      const ability = getUseAbilityInstruction({
        session: this.key,
        run,
        monsters,
        player,
        direction,
        number,
      });
      return { ...ability, accounts: [...ability.accounts, ...this.players(AccountRole.READONLY)] };
    });
    // Where Kestrel lands depends on the monsters as the chain has them at
    // that moment, and so may the end of Wren's dash: both are put where it
    // says once it has answered.
    if (hero === Hero.Kestrel || hero === Hero.Wren) this.astray = true;
    return { hero, direction, from, tiles };
  }

  /** Whether nothing can stand on a tile: wall, a chest, or the dungeon's master asleep. */
  isSolid(x: number, y: number): boolean {
    const asleep = this.floor!.underMaster(x, y) && this.masterSleeps();
    return this.floor!.isWall(x, y) || !!this.chestAt(x, y) || asleep;
  }

  /** The living monster on a tile. */
  monsterAt(x: number, y: number): Monster | undefined {
    return this.monsters?.list.find((m) => m.health > 0 && covers(m, x, y));
  }

  /**
   * Walks one tile if the hero is free to. The hero moves at once and the
   * rollup hears of it after; returns whether they moved.
   */
  step(direction: Direction): boolean {
    if (!this.canAct()) return false;
    const turned = this.facing !== direction;
    this.facing = direction;
    const to = ahead(this.hero.x, this.hero.y, direction);
    if (this.isSolid(to.x, to.y)) return false;
    if (this.monsterAt(to.x, to.y)) {
      // A monster in the way is shown leaning into, once for every while the key is held.
      const now = performance.now();
      if (now >= this.leanedAt + LEAN_AGAIN_MS) [this.leaned, this.leanedAt] = [to, now];
      return false;
    }
    if (turned && this.rivalAt(to.x, to.y)) {
      // Heroes can walk past each other, so a turn toward a rival is only a
      // turn at first: time to strike before the key carries the hero on.
      this.readyAt = performance.now() + Number(this.stepSlots()) * MS_PER_SLOT;
      return false;
    }
    const from = this.hero;
    this.hero = to;
    const { run, monsters, player } = this.at!;
    this.act(
      this.stepSlots(),
      (number) =>
        getMovePlayerInstruction({ session: this.key, run, monsters, player, direction, number }),
      // A step that is turned down is taken back at once, so the ones after
      // it start from where the chain has the hero and not a tile off.
      (error) => {
        this.hero = { x: this.hero.x + from.x - to.x, y: this.hero.y + from.y - to.y };
        if (error instanceof Refused && error.code === PAWNISHED_ERROR__BLOCKED) this.bumped = to;
      },
    );
    return true;
  }

  /**
   * Swings the hero's weapon the way they face, or if nothing is in reach
   * there, the way a monster is: a hero whose weapon reaches far could not
   * turn to one otherwise without walking up to it. They never turn to
   * another hero by themselves: that one has to be faced. Returns the tiles
   * on which the swing lands on a monster or a rival, none for a miss, or
   * nothing if the hero was not free to swing.
   */
  swing(): { x: number; y: number }[] | undefined {
    if (!this.canAct() || this.reeling()) return undefined;
    const { hero } = this.player!;
    const taken = ({ x, y }: { x: number; y: number }) =>
      !!this.monsterAt(x, y) || !!this.rivalAt(x, y);
    const lands = (way: Direction) =>
      reached(hero, this.hero, way, ({ x, y }) => this.floor!.isWall(x, y), taken).filter(taken);
    let struck = lands(this.facing);
    for (const way of [Direction.Up, Direction.Right, Direction.Down, Direction.Left]) {
      if (struck.length > 0) break;
      const there = lands(way);
      if (!there.some(({ x, y }) => this.monsterAt(x, y))) continue;
      struck = there;
      this.facing = way;
    }
    if (struck.length === 0) {
      // A swing at nothing would be turned down, so it only costs the time.
      this.readyAt = performance.now() + Number(swingSlots(hero)) * MS_PER_SLOT;
      return struck;
    }
    const { run, monsters, player } = this.at!;
    const direction = this.facing;
    this.act(swingSlots(hero), (number) => {
      const attack = getAttackInstruction({
        session: this.key,
        run,
        monsters,
        player,
        direction,
        number,
      });
      return { ...attack, accounts: [...attack.accounts, ...this.players(AccountRole.READONLY)] };
    });
    return struck;
  }

  /** Whether the hero is free to step, strike or cast right now. */
  canAct(): boolean {
    const inside = this.stage === "playing" && !!this.player && this.isInside(this.player);
    return inside && performance.now() >= this.readyAt;
  }

  /**
   * Sends a step or a swing and books the time it takes, as the program
   * does. If one is turned down, the hero goes back to where the chain has them.
   */
  private act(
    slots: bigint,
    build: (number: number) => Instruction,
    undo?: (error: unknown) => void,
  ): void {
    this.readyAt = Math.max(this.readyAt, performance.now()) + Number(slots) * MS_PER_SLOT;
    this.dispatch(slots, build, undo, true);
  }

  /**
   * The network may hold an action up, and then the next one reaches the
   * program too soon after it, or even before it. Nothing was wrong with
   * such an action but its timing, so it goes out once more, in the hero's
   * next free moment: they stand for a step instead of being put back.
   */
  private dispatch(
    slots: bigint,
    build: (number: number) => Instruction,
    undo: ((error: unknown) => void) | undefined,
    first: boolean,
  ): void {
    const rollup = this.rollup!;
    this.action += 1;
    this.underway += 1;
    rollup
      .send(build(this.action))
      .catch((error) => {
        const mistimed = error instanceof Refused && MISTIMED.includes(error.code);
        if (!first || !mistimed) {
          undo?.(error);
          this.astray = true;
          return;
        }
        const wait = Math.max(0, this.readyAt - performance.now());
        this.readyAt = Math.max(this.readyAt, performance.now()) + Number(slots) * MS_PER_SLOT;
        // Still under way while it waits, so nobody is put back in between.
        this.underway += 1;
        setTimeout(() => {
          if (this.rollup !== rollup) return;
          this.underway -= 1;
          this.dispatch(slots, build, undo, false);
        }, wait);
      })
      .finally(() => {
        if (this.rollup !== rollup) return;
        this.underway -= 1;
        if (this.astray && this.underway === 0) void this.comeBack();
      });
  }

  private async comeBack(): Promise<void> {
    // If this fails, the next step or swing that is turned down tries again.
    const account = await this.rollup?.fetch(this.at!.player).catch(() => undefined);
    if (!account?.exists || this.underway > 0) return;
    const truth = decodePlayerState(account).data;
    this.hero = { x: truth.x, y: truth.y };
    this.astray = false;
  }

  /** The accounts of everyone in the run, in seat order, as the program wants them. */
  private players(role: AccountRole.READONLY | AccountRole.WRITABLE): AccountMeta[] {
    return this.at!.players.map((address) => ({ address, role }));
  }

  /** Works out where a run keeps its monsters and our player. */
  private async locate(run: Address): Promise<void> {
    const [[monsters], [player]] = await Promise.all([
      findMonstersPda({ run }),
      findPlayerPda({ run, wallet: this.owner }),
    ]);
    this.at = { run, monsters, player, players: [] };
  }

  /** Follows the run from wherever it has got to: its lobby, its rollup or back home. */
  private async play(run: Address): Promise<void> {
    await this.locate(run);
    this.run = this.monsters = this.player = undefined;
    this.map = this.floor = undefined;
    this.party = [];
    this.broughtHome =
      this.paid =
      this.owedBelow =
      this.cut =
      this.ticket =
      this.payout =
        undefined;
    this.errand?.close();
    this.errand = this.errandBack = undefined;
    this.paysLater = false;
    this.signing = false;
    this.ticksSent = this.waveAsked = this.readyAt = this.underway = 0;
    this.astray = false;
    this.bumped = this.leaned = undefined;

    // Solana's nodes do not all show a new account at the same moment.
    const home = await this.eventually(async () => {
      const account = await this.atHome(run);
      return account.exists ? account : undefined;
    });
    const atHome = home.programAddress === PAWNISHED_PROGRAM_ADDRESS;
    const left = decodeRun(home).data;
    if (atHome && left.phase === Phase.Lobby) return this.wait(run);
    // Solana keeps a run as it was when its lobby closed, so these are all its players.
    this.at!.players = await Promise.all(
      seated(left).map(async (wallet) => (await findPlayerPda({ run, wallet }))[0]),
    );
    this.rollup = await Rollup.open(ROLLUPS[left.region], this.key);
    // The errand, if one was taken, is read on the private rollup while the hero walks down.
    const errand = await errandOf(run, this.owner);
    if ((await this.atHome(errand)).exists) this.errand = new Sealed(errand, this.key);
    const found = "Fetching the run you were in…";
    if (atHome) return this.wrapUp(found);
    void this.errand?.read();

    this.heading = left;
    this.note = WALKING_DOWN;
    const rollup = this.rollup;
    const arrived = await this.eventually(async () => {
      const account = await rollup.fetch(run);
      return account.exists && account.programAddress === PAWNISHED_PROGRAM_ADDRESS
        ? decodeRun(account).data
        : undefined;
    });
    // A room that was called off has ended without ever beginning, whoever called it.
    const calledOff = "The room never got down. The purses go back…";
    if (arrived.phase === Phase.Ended)
      return this.wrapUp(arrived.endsAtSlot === 0n ? calledOff : found);
    // The oracle draws the map as the run begins: nobody knows it sooner.
    const begun = arrived.phase === Phase.Starting ? await this.begin() : arrived;
    if (!begun || begun.phase === Phase.Ended) return this.wrapUp(calledOff);
    this.map = mapOf(begun);
    this.floor = this.floorOf(this.map);

    const { monsters, player, players } = this.at!;
    rollup.watch(run, (account) => (this.run = decodeRun(account).data));
    rollup.watch(monsters, (account) => (this.monsters = decodeMonsters(account).data));
    players.forEach((address, i) =>
      rollup.watch(address, (account) => {
        this.party[i] = decodePlayerState(account).data;
        if (address === player) this.player = this.party[i];
      }),
    );
    const hero = await this.eventually(async () => {
      const everyone = players.every((_, i) => this.party[i]);
      return this.run && this.monsters && everyone ? this.player : undefined;
    });

    this.hero = { x: hero.x, y: hero.y };
    this.action = hero.lastAction;
    this.stage = "playing";
    this.note = "";
    this.beat = setInterval(() => this.pulse(), 20);
  }

  /**
   * Gets everyone to the rollup and asks the oracle there for the draw the
   * run begins with, and returns the run as it began. Nothing if the room is
   * still not complete, or the oracle
   * has not answered, when its time to begin is over.
   */
  private async begin(): Promise<Run | undefined> {
    const { run, monsters } = this.at!;
    const ready = getReadyRunInstruction({ payer: this.key, run, monsters });
    const everyone = {
      ...ready,
      accounts: [...ready.accounts, ...this.players(AccountRole.WRITABLE)],
    };
    const since = performance.now();
    let down = false;
    for (;;) {
      const waited = performance.now() - since;
      down ||= await this.sendDown(waited > STRAGGLER_MS);
      // Refused while someone is still on their way, and once the run has begun.
      const asked = await this.rollup!.send(everyone).then(
        () => true,
        () => false,
      );
      const begun = await this.begun(asked ? ANSWER_MS : 0);
      if (begun || waited > CALL_OFF_MS) return begun;
      await sleep(300);
    }
  }

  /** The run once it has begun, looking for up to this long. */
  private async begun(ms: number): Promise<Run | undefined> {
    const until = performance.now() + ms;
    for (;;) {
      const account = await this.rollup!.fetch(this.at!.run);
      const run = account.exists ? decodeRun(account).data : undefined;
      if (run && run.phase !== Phase.Starting) return run;
      if (performance.now() >= until) return undefined;
      await sleep(100);
    }
  }

  /**
   * Sends our player after the run to its rollup, and with `stragglers` also
   * anyone else who is still on Solana. Says whether everyone has left.
   */
  private async sendDown(stragglers: boolean): Promise<boolean> {
    const { run, player, players } = this.at!;
    const accounts = await fetchEncodedAccounts(this.solana, players, { commitment: "confirmed" });
    const behind = accounts.filter(
      (account) => account.exists && account.programAddress === PAWNISHED_PROGRAM_ADDRESS,
    );
    for (const { address } of behind) {
      if (address !== player && !stragglers) continue;
      await this.pay(async ({ payer }) => [
        await getDelegatePlayerInstructionAsync({ payer, run, player: address }),
      ])
        // Their own page may have sent them in the same moment.
        .catch(() => {});
    }
    return behind.length === 0;
  }

  /** It is over when time is up, or sooner when everyone has fallen or walked out. */
  private looksOver(): boolean {
    const { run, rollup } = this;
    return (
      run!.phase === Phase.Ended ||
      rollup!.slot() >= Number(run!.endsAtSlot) ||
      !this.party.some((player) => this.isInside(player))
    );
  }

  /**
   * Ends the run here once a fresh look at the rollup agrees that it is over.
   * What the page was last told can be old news, and a run ended on that
   * leaves its hero waiting at a gate that is not closing.
   */
  private async close(): Promise<void> {
    const { run, monsters, player, players } = this.at!;
    const rollup = this.rollup!;
    const look = Promise.all([
      rollup.fetch(run),
      rollup.fetch(monsters),
      Promise.all(players.map((address) => rollup.fetch(address))),
      rollup.setClock(),
    ]);
    // With no answer from the rollup the run ends as it always did, on what the page has.
    const [played, ledger, party] = await look.catch(() => []);
    const everyone = party?.flatMap((one) => (one.exists ? [decodePlayerState(one).data] : []));
    if (played?.exists && ledger?.exists && everyone?.length === players.length) {
      this.run = decodeRun(played).data;
      this.monsters = decodeMonsters(ledger).data;
      this.party = everyone;
      this.player = everyone[players.indexOf(player)];
      if (!this.looksOver()) return console.warn("the run looked over and is not");
    }
    await this.wrapUp();
  }

  /** What has to happen on its own while a run is played. */
  private pulse(): void {
    const { run, monsters, rollup } = this;
    if (!run || !monsters || !rollup || this.stage !== "playing") return;
    if (this.looksOver()) {
      // Every step of the way home can be taken up where it stopped.
      this.closing ??= this.attempt(() => this.close(), LOOKS).finally(
        () => (this.closing = undefined),
      );
      return;
    }
    // Without the crank, each player's page keeps the monsters moving.
    const sinceBegin = rollup.slot() - LATE_TICK_SLOTS - beganAtSlot(run);
    const due = Math.floor(sinceBegin / Number(TICK_SLOTS));
    if (due > Math.max(this.ticksSent, monsters.ticks)) {
      this.ticksSent = due;
      rollup.send(this.tick()).catch(() => {});
    }
    // And asks the oracle for the next mark of the tide, once in every wave.
    // One page asking is enough, so each seat waits a tick longer than the
    // one before it.
    const [wave, into] = [Math.floor(due / TIDE_TICKS), due % TIDE_TICKS];
    if (
      wave > Math.max(this.waveAsked, monsters.tideAsked) &&
      into >= LATE_ASK_TICKS + (this.player?.seat ?? 0)
    ) {
      this.waveAsked = wave;
      rollup.send(this.askTide()).catch(() => {});
    }
  }

  /** How many monster ticks were due by a slot, as the program counts them. */
  private tickAt(run: Run, slot: number): number {
    const played = Math.min(slot, Number(run.endsAtSlot)) - beganAtSlot(run);
    return Math.max(0, Math.floor(played / Number(TICK_SLOTS)));
  }

  /** The rollup slot at which time is up. The run ends when the hounds have had theirs. */
  private timeUpAt(run: Run): number {
    return Number(run.endsAtSlot) - overtimeSlots(run.room);
  }

  /** The rollup slot at which a run's gate opens. */
  private gateOpensAt(run: Run): number {
    return beganAtSlot(run) + gateSlots(run.room);
  }

  private tick() {
    const { run, monsters } = this.at!;
    const tick = getTickRunInstruction({ run, monsters });
    return { ...tick, accounts: [...tick.accounts, ...this.players(AccountRole.READONLY)] };
  }

  private askTide() {
    const { run, monsters } = this.at!;
    return getAskTideInstruction({ payer: this.key, run, monsters });
  }

  /**
   * Plays the ticks a run still owes, several transactions at a time. A run
   * falls far behind when nobody kept it going: a browser slows a page it
   * has hidden to a crawl.
   */
  private async catchUp(): Promise<void> {
    const { run, monsters } = this.at!;
    const rollup = this.rollup!;
    for (let before = -1; ;) {
      const [played, ledger] = await Promise.all([rollup.fetch(run), rollup.fetch(monsters)]);
      if (!played.exists || !ledger.exists) return;
      const { ticks } = decodeMonsters(ledger).data;
      const due = this.tickAt(decodeRun(played).data, rollup.slot());
      // Our clock can be a tick ahead of the rollup's: then there is nothing left to play.
      if (ticks >= due || ticks === before) return;
      before = ticks;
      const calls = Math.min(Math.ceil((due - ticks) / MAX_TICKS_PER_CALL), CATCH_UP_CALLS);
      await Promise.allSettled(Array.from({ length: calls }, () => rollup.send(this.tick())));
    }
  }

  /** Ends the run on the rollup, waits for it on Solana and closes it there. */
  private async wrapUp(note?: string): Promise<void> {
    this.stage = "leaving";
    this.note =
      note ??
      (this.player?.leftAtSlot
        ? "Out through the gate…"
        : this.slain()
          ? "A rival struck you down…"
          : this.health() === 0
            ? "You fell…"
            : "The gate closes…");
    clearInterval(this.beat);
    this.reckon();
    const { run, monsters, player } = this.at!;
    const rollup = this.rollup!;
    // Opened now, so that it is on Solana by the time the coins are counted.
    const opened = this.errand?.open(this.solana) ?? Promise.resolve(false);

    const settle = getSettleRunInstruction({ payer: this.key, run, monsters });
    const settleRun = {
      ...settle,
      accounts: [...settle.accounts, ...this.players(AccountRole.READONLY)],
    };
    await this.bringHome(run, async () => {
      try {
        await rollup.send(settleRun);
      } catch (error) {
        // What never reached the program is sent again.
        if (!(error instanceof Refused)) return false;
        if (error.code === PAWNISHED_ERROR__TICKS_BEHIND) await this.catchUp();
        // Any no but "not yet" means it has ended already and is on its way.
        return (
          error.code !== PAWNISHED_ERROR__TICKS_BEHIND && error.code !== PAWNISHED_ERROR__NOT_OVER
        );
      }
      return true;
    });

    this.note = "Carrying your coins up to Solana…";
    const settlePlayer = getSettlePlayerInstruction({ payer: this.key, run, player });
    await this.bringHome(player, () =>
      rollup.send(settlePlayer).then(
        () => true,
        // A no means the player is on the way home already.
        (error) => error instanceof Refused,
      ),
    );

    const [ended, home, ledger] = await Promise.all(
      [run, player, monsters].map((address) => this.atHome(address)),
    );
    if (ended.exists && home.exists && ledger.exists) {
      // As it ended, for a run that was picked up after it was over.
      this.run = decodeRun(ended).data;
      this.player = decodePlayerState(home).data;
      this.monsters = decodeMonsters(ledger).data;
      const { rentPayer: runRent } = this.run;
      const { rentPayer: playerRent } = this.player;
      if (this.run.endsAtSlot > 0n) this.noteOwed(this.run, this.player, this.monsters);
      const { hero } = this.player;
      this.note = "Paying out to your wallet…";
      const [before, walletHeller, contract, errandHome, errand] = await Promise.all([
        this.count(),
        this.heller.accountOf(this.owner),
        contractOf(this.owner, hero),
        opened,
        this.errand?.address ?? errandOf(run, this.owner),
      ]);
      const [record] = await findRecordPda({ wallet: this.owner });
      const repaid = this.standings![hero].repaid;
      // The errand's address is named after the rest whether there is one or
      // not. One that is back on Solana comes with the note of what the
      // wallet was last asked, and is closed with the player.
      const named = (errandHome ? await paidWith(errand, this.owner) : [errand]).map((address) => ({
        address,
        role: AccountRole.WRITABLE,
      }));
      // After a run that never began, what the hero's arm gave for it goes back in.
      const unused = this.run.endsAtSlot === 0n && this.player.armLeft > 0;
      const arm = unused ? await armWornBy(this.solana, this.owner, player) : [];
      this.payout = await this.pay(async () => {
        const close = await getClosePlayerInstructionAsync({
          run,
          monsters,
          player,
          contract,
          record,
          playerRent,
          runRent,
          mint: this.heller.mint,
          walletHeller,
          bag: await this.bagOf(),
        });
        return [{ ...close, accounts: [...close.accounts, ...named, ...arm] }];
      }).catch(async (error) => {
        // The crank closes for whoever takes too long. Then it is done all the same.
        if (!(await this.atHome(player)).exists) return undefined;
        // An errand still out holds the payout up for a while, and the crank pays it then.
        if (error instanceof Refused && error.code === PAWNISHED_ERROR__ERRAND_OUT) {
          this.paysLater = true;
          return undefined;
        }
        throw error;
      });
      // Until it is paid, the sums the run ended with stand. What the wallet
      // gained is only the payout's if nothing else was paid in meanwhile.
      if (this.payout !== undefined) {
        this.broughtHome = (await this.count()) - before;
        this.cut = this.standings![hero].repaid - repaid;
      }
      // The stamp on the errand is read from Solana, where the payout wrote it.
      if (this.errand && !this.paysLater) {
        this.errandBack = await paidBack(this.solana, run, this.owner).catch(() => undefined);
      }
      await this.collectTickets();
    }
    this.forget();
    this.stage = "over";
    this.note = "";
  }

  /**
   * Has the rollup hand an account back and waits until Solana has it.
   * `settle` says whether the rollup has let go; until then it is asked again.
   */
  private async bringHome(address: Address, settle: () => Promise<boolean>): Promise<void> {
    let settled = false;
    await this.eventually(async () => {
      if (await this.isHome(address)) return true;
      settled ||= await settle();
      return false;
    }, HOMECOMING_MS);
  }

  /** Whether an account is back on Solana in our program's hands, or gone. */
  private async isHome(address: Address): Promise<boolean> {
    const account = await this.atHome(address);
    return !account.exists || account.programAddress === PAWNISHED_PROGRAM_ADDRESS;
  }

  /** An account as Solana has it. */
  private atHome(address: Address): Promise<MaybeEncodedAccount> {
    return fetchEncodedAccount(this.solana, address, { commitment: "confirmed" });
  }

  /**
   * Sends a transaction to Solana. The team pays for it; when it cannot, a
   * player who brought a wallet pays for themselves. `build` is told who
   * pays and who signs as the hero's wallet.
   */
  private async pay(build: (signers: Signers) => Promise<Instruction[]>): Promise<string> {
    const { own, sponsor } = this;
    const payer = sponsor.signer;
    if (!own) return sponsor.send(await build({ payer, wallet: this.key }));
    // Asked first, so that the wallet is not shown a transaction the team then turns down.
    if (await sponsor.pays()) {
      try {
        // The wallet's place is kept free: it signs once the team has.
        const wallet = createNoopSigner(own.address);
        return await sponsor.send(await build({ payer, wallet }), own);
      } catch (error) {
        if (!(error instanceof NotPaying)) throw error;
      }
    }
    this.note = "The house is out of coin. Your wallet pays for this one…";
    return sendPaidBy(this.solana, own, await build({ payer: own, wallet: own }));
  }

  private forget(): void {
    // What the goods stood at is kept for the square's board.
    if (this.run?.endsAtSlot && this.monsters && this.rollup) {
      this.closes = GOODS.map(({ good }) => this.price(good));
    }
    this.memory.set(null);
    this.owner = (this.own ?? this.key).address;
    this.rollup?.close();
    this.rollup = undefined;
  }

  /** Asks until there is an answer. Chains take a moment to show things. */
  private async eventually<T>(
    ask: () => Promise<T | undefined | false>,
    patience = PATIENCE_MS,
  ): Promise<T> {
    const deadline = performance.now() + patience;
    for (;;) {
      // A request that gets no reply must not hold everything up: it is asked again.
      const answer = await Promise.race([ask(), sleep(ASK_MS).then(() => undefined)]);
      if (answer !== undefined && answer !== false) return answer;
      if (performance.now() > deadline) throw new Error("The chain did not answer in time.");
      await sleep(300);
    }
  }

  /** Runs one leg of the journey; if it fails, says so and lets the player try again. */
  private async attempt(leg: () => Promise<void>, tries = 1): Promise<void> {
    try {
      await leg();
    } catch (error) {
      console.error(error);
      // What the network dropped is tried again before the player hears of it.
      if (tries > 1 && (isSolanaError(error) || error instanceof TypeError)) {
        await sleep(LOOK_AGAIN_MS);
        return this.attempt(leg, tries - 1);
      }
      clearInterval(this.beat);
      this.rollup?.close();
      this.rollup = undefined;
      this.stage = "idle";
      this.note = inWords(error);
    }
  }
}
