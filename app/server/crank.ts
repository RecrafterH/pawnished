// The crank: does for every run what must happen whether or not its players
// are still at their pages. It moves the monsters, asks the oracle for the
// tide, sends a room down that is slow to start, ends a run when its time is
// up, brings every player home and pays them out with their errand, clears
// away the errands that were left behind, and sends the players of a lobby
// that was walked away from home with their purses.
//
// All of that is open to anyone by the program's own rules, so the crank
// holds nothing worth taking: on the rollups it signs with a key it makes up
// when it starts, and what costs SOL on Solana it hands to the payer
// service like any page. Two cranks at once do no harm either.
//
// Run it with `pnpm crank` (PAYER_URL says where the payer service is).

import {
  AccountRole,
  createSolanaRpc,
  fetchEncodedAccounts,
  generateKeyPairSigner,
  getBase58Decoder,
  parseBase64RpcAccount,
  type Account,
  type Address,
  type Base58EncodedBytes,
  type Instruction,
  type MaybeEncodedAccount,
  type TransactionSigner,
} from "@solana/kit";
import { getCreateAssociatedTokenIdempotentInstructionAsync } from "@solana-program/token";
import { contractOf, earnedTicket, writeTicket } from "../src/chain/contracts";
import { ROLLUPS, SOLANA } from "../src/chain/endpoints";
import { errandOf, openErrand, paidWith, sealErrand } from "../src/chain/errand";
import { Refused } from "../src/chain/errors";
import { armWornBy } from "../src/chain/gear";
import { Heller } from "../src/chain/heller";
import { beganAtSlot, runsHeld, seated } from "../src/chain/lobbies";
import { Rollup } from "../src/chain/rollup";
import { Sponsor } from "../src/chain/sponsor";
import {
  decodeErrand,
  decodeMonsters,
  decodePlayerState,
  decodeRun,
  ERRAND_DISCRIMINATOR,
  ERRAND_WAIT_SECONDS,
  findMonstersPda,
  findPlayerPda,
  findBagPda,
  findRecordPda,
  getAskTideInstruction,
  getClosePlayerInstructionAsync,
  getDelegatePlayerInstructionAsync,
  getDropErrandInstruction,
  getLeaveLobbyInstructionAsync,
  getReadyRunInstruction,
  getSettlePlayerInstruction,
  getSettleRunInstruction,
  getTickRunInstruction,
  PAWNISHED_ERROR__NOT_OVER,
  PAWNISHED_ERROR__TICKS_BEHIND,
  PAWNISHED_PROGRAM_ADDRESS,
  LOBBY_ABANDONED_SECONDS,
  Phase,
  Region,
  START_SECONDS,
  TICK_SLOTS,
  TIDE_TICKS,
  type Run,
} from "../src/generated";

const PAYER_URL = process.env.PAYER_URL ?? "http://127.0.0.1:8787";

/** How often the runs are looked at: on a rollup, and on Solana. */
const LOOK_MS = 2_000;
const HOME_LOOK_MS = 5_000;
/** How often the clock is checked for a tick that has fallen due. */
const BEAT_MS = 20;
/**
 * Our slot clock can be a few slots ahead of the rollup's. A tick sent that
 * early would find nothing to do, so ticks go out this much after they fall due.
 */
const TICK_MARGIN_SLOTS = 3;
/** The pages send a room down themselves. This long after its lobby closed, we help. */
const HELP_SECONDS = 10n;
/** A room that has not begun by now never will, and is called off. */
const CALL_OFF_SECONDS = START_SECONDS + 5n;
/**
 * A page pays its own player out and shows what came back. Once the player
 * has been back on Solana for this long, we do it.
 */
const CLOSE_GRACE_MS = 30_000;
/**
 * A player whose errand is still out waits for it until the program pays
 * them without it, `ERRAND_WAIT_SECONDS` after their lobby closed, and a
 * little longer for our clock against Solana's.
 */
const ERRAND_WAIT_MARGIN_MS = 30_000;
/** A lobby left this long, and a little longer, has been walked away from: its purses go home. */
const ABANDONED_MS = Number(LOBBY_ABANDONED_SECONDS) * 1000 + 30_000;
/** How often such an errand is asked for meanwhile. It is refused until its time is up. */
const ERRAND_ASK_MS = 30_000;
/** How often the errands that were left behind are looked through. */
const SWEEP_MS = 60_000;
/** Our clock can be a moment ahead of the rollup's. Then a run is not over yet, and we ask again. */
const AHEAD_MS = 250;
/**
 * What fails is tried again after this long, and twice as long each time,
 * up to the cap. The first wait is longer than a look takes: a run that has
 * just gone home is off our list before it is tried again.
 */
const RETRY_MS = { first: 3_000, cap: 600_000 };

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** A run we look after, and how far we have got with it. */
type Charge = {
  address: Address;
  run: Run;
  monsters: Address;
  /** Its players' accounts, in seat order. */
  players: Address[];
  ticksSent: number;
  waveAsked: number;
  /** Everyone has fallen or walked out, as of the last look. */
  deserted: boolean;
  busy: boolean;
  /** After a failure: when to try again, how long the next wait is, and what went wrong. */
  restUntil: number;
  wait: number;
  complaint?: string;
};

/**
 * A run that is back on Solana: when we first saw each of its players there
 * or on their way, when we first saw each of them back, and when we last
 * asked for the errand of one who waits for it.
 */
type Ended = Charge & Record<"seen" | "back" | "asked", Map<Address, number>>;

const key = await generateKeyPairSigner();
const solana = createSolanaRpc(SOLANA);
/** The runs that have come home to Solana, by address. */
const home = new Map<Address, Ended>();

const nameOf = (region: Region) => Region[region].toLowerCase();

/** Asks until there is an answer, so a bad minute on the network at the start is waited out. */
async function firstAnswer<T>(from: string, ask: () => Promise<T>): Promise<T> {
  for (;;) {
    try {
      return await ask();
    } catch (error) {
      console.warn(`${from} does not answer:`, error);
      await sleep(RETRY_MS.first);
    }
  }
}

/** One line for the log. */
function say(charge: Charge, text: string): void {
  console.log(`${nameOf(charge.run.region)} ${charge.address} ${text}`);
}

async function chargeOf({ address, data: run }: Account<Run>): Promise<Charge> {
  const [[monsters], players] = await Promise.all([
    findMonstersPda({ run: address }),
    Promise.all(
      seated(run).map(async (wallet) => (await findPlayerPda({ run: address, wallet }))[0]),
    ),
  ]);
  return {
    address,
    run,
    monsters,
    players,
    ticksSent: 0,
    waveAsked: 0,
    deserted: false,
    busy: false,
    restUntil: 0,
    wait: RETRY_MS.first,
  };
}

/**
 * Does one thing for a run, one at a time per run. A run that keeps failing
 * is left alone for longer and longer: a run left behind by an older build
 * of the program can be beyond anyone's help.
 */
async function attend(charge: Charge, work: () => Promise<void>): Promise<void> {
  if (charge.busy || Date.now() < charge.restUntil) return;
  charge.busy = true;
  try {
    await work();
    charge.wait = RETRY_MS.first;
  } catch (error) {
    charge.restUntil = Date.now() + charge.wait;
    // A first failure is mostly a page doing the same thing in the same
    // moment. What fails again is said, once.
    const complaint = reason(error);
    if (charge.wait > RETRY_MS.first && complaint !== charge.complaint) {
      say(charge, `failed: ${complaint}`);
      charge.complaint = complaint;
    }
    charge.wait = Math.min(2 * charge.wait, RETRY_MS.cap);
  } finally {
    charge.busy = false;
  }
}

/** Why something failed, in a line. */
function reason(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  // Anchor's number for an account it cannot read: the layout has changed since.
  return text.includes("custom program error: 0xbbb")
    ? "left by an older build of the program, which this one cannot read"
    : text;
}

/** An instruction with a run's players after its own accounts, as the program wants them. */
function withPlayers(instruction: Instruction, charge: Charge, role: AccountRole): Instruction {
  const players = charge.players.map((address) => ({ address, role }));
  return { ...instruction, accounts: [...(instruction.accounts ?? []), ...players] };
}

/** The runs of one rollup. */
class Watch {
  private readonly rpc;
  private readonly charges = new Map<Address, Charge>();

  private constructor(
    private readonly region: Region,
    private readonly rollup: Rollup,
  ) {
    this.rpc = createSolanaRpc(ROLLUPS[region]);
  }

  /** Opens the watch on a rollup, however long it takes to reach it. */
  static async open(region: Region): Promise<Watch> {
    const rollup = await firstAnswer(nameOf(region), () => Rollup.open(ROLLUPS[region], key));
    const watch = new Watch(region, rollup);
    setInterval(() => watch.beat(), BEAT_MS);
    void watch.keepLooking();
    return watch;
  }

  /** Sends one player of an ended run home from this rollup. */
  settlePlayer(run: Address, player: Address): Promise<void> {
    return this.rollup.send(getSettlePlayerInstruction({ payer: key, run, player }));
  }

  /**
   * Opens an errand on this rollup and sends it home. That is refused until
   * anyone may, which is a while after it was sealed. One its player left
   * unsealed is sealed now, so that the while begins.
   */
  async freeErrand(errand: Address): Promise<void> {
    try {
      await this.rollup.send(await openErrand(key, errand));
    } catch {
      await this.rollup.send(await sealErrand(key, errand));
    }
  }

  private async keepLooking(): Promise<never> {
    for (;;) {
      await this.look().catch((error) =>
        console.warn(`${nameOf(this.region)} look failed:`, error),
      );
      await sleep(LOOK_MS);
    }
  }

  /**
   * Finds the runs that are on this rollup and reads how each one stands. A
   * rollup also keeps copies of runs it only once read from Solana, which
   * are another rollup's or nobody's any more.
   */
  private async look(): Promise<void> {
    const live = (await runsHeld(this.rpc)).filter(
      ({ data }) =>
        data.region === this.region &&
        (data.phase === Phase.Starting || data.phase === Phase.Running),
    );
    const gone = new Set(this.charges.keys());
    for (const account of live) {
      gone.delete(account.address);
      const charge = this.charges.get(account.address) ?? (await chargeOf(account));
      charge.run = account.data;
      this.charges.set(account.address, charge);
    }
    gone.forEach((address) => this.charges.delete(address));

    await Promise.all(
      [...this.charges.values()].map((charge) =>
        charge.run.phase === Phase.Starting
          ? attend(charge, () => this.sendDown(charge))
          : this.read(charge).catch(() => {}),
      ),
    );
  }

  /** Reads who is still inside a run, and which wave of the tide was last asked for. */
  private async read(charge: Charge): Promise<void> {
    const [ledger, ...players] = await fetchEncodedAccounts(
      this.rpc,
      [charge.monsters, ...charge.players],
      { commitment: "processed" },
    );
    if (!ledger.exists || !players.every((player) => player.exists)) return;
    const monsters = decodeMonsters(ledger).data;
    charge.waveAsked = Math.max(charge.waveAsked, monsters.tideAsked);
    charge.deserted = players.every((account) => {
      const player = decodePlayerState(account).data;
      // Each hero has a health of their own, which the monsters' account keeps.
      const { damage, health } = monsters;
      return player.leftAtSlot !== 0n || damage[player.seat] >= health[player.seat];
    });
  }

  /**
   * Helps a room that is slow to start: sends whoever is still on Solana
   * after it, asks the oracle for the draw the run begins with, and calls
   * the room off when its time to begin is over.
   */
  private async sendDown(charge: Charge): Promise<void> {
    const { address: run, monsters, players } = charge;
    const waited = BigInt(Math.floor(Date.now() / 1000)) - charge.run.startedAt;
    if (waited < HELP_SECONDS) return;
    if (waited >= CALL_OFF_SECONDS) {
      await this.rollup.send(getSettleRunInstruction({ payer: key, run, monsters }));
      return say(charge, "never began, called off");
    }
    const behind = (
      await fetchEncodedAccounts(solana, players, { commitment: "confirmed" })
    ).filter((account) => account.exists && account.programAddress === PAWNISHED_PROGRAM_ADDRESS);
    const sponsor = await Sponsor.find(PAYER_URL);
    for (const { address: player } of behind) {
      const payer = sponsor.signer;
      await sponsor.send([await getDelegatePlayerInstructionAsync({ payer, run, player })]);
      say(charge, `sent ${player} down`);
    }
    // Refused while someone is still on their way, and once the run has begun.
    const ready = getReadyRunInstruction({ payer: key, run, monsters });
    await this.rollup.send(withPlayers(ready, charge, AccountRole.WRITABLE)).catch(() => {});
  }

  /** What a run that is being played needs right now. */
  private beat(): void {
    const slot = this.rollup.slot() - TICK_MARGIN_SLOTS;
    for (const charge of this.charges.values()) {
      const { run, address, monsters } = charge;
      if (run.phase !== Phase.Running || charge.busy || Date.now() < charge.restUntil) continue;
      const ends = Number(run.endsAtSlot);
      if (slot >= ends || charge.deserted) {
        void attend(charge, () => this.settle(charge));
        continue;
      }
      const due = Math.floor((slot - beganAtSlot(run)) / Number(TICK_SLOTS));
      if (due > charge.ticksSent) {
        charge.ticksSent = due;
        this.rollup.send(this.tick(charge)).then(
          () => (charge.wait = RETRY_MS.first),
          // The last tick may find the run just ended. A run whose every
          // tick fails is left to rest.
          (error) => void attend(charge, () => Promise.reject(error)),
        );
      }
      // A new mark for the tide, once in every wave.
      const wave = Math.floor(due / TIDE_TICKS);
      if (wave > charge.waveAsked) {
        charge.waveAsked = wave;
        // Refused if a page asked first.
        this.rollup
          .send(getAskTideInstruction({ payer: key, run: address, monsters }))
          .catch(() => {});
      }
    }
  }

  private tick(charge: Charge): Instruction {
    const tick = getTickRunInstruction({ run: charge.address, monsters: charge.monsters });
    return withPlayers(tick, charge, AccountRole.READONLY);
  }

  /** Ends a run and sends it home with its monsters, and its players after it. */
  private async settle(charge: Charge): Promise<void> {
    const { address: run, monsters } = charge;
    const settle = getSettleRunInstruction({ payer: key, run, monsters });
    try {
      await this.rollup.send(withPlayers(settle, charge, AccountRole.READONLY));
    } catch (error) {
      const code = error instanceof Refused ? error.code : undefined;
      // The monsters' last ticks decide who is alive, so they are played first.
      if (code === PAWNISHED_ERROR__TICKS_BEHIND) return this.rollup.send(this.tick(charge));
      if (code === PAWNISHED_ERROR__NOT_OVER)
        return void (charge.restUntil = Date.now() + AHEAD_MS);
      // A page that is still there ends its run too, and may have been first.
      const now = await this.rollup.fetch(run);
      const playing = now.exists && now.programAddress === PAWNISHED_PROGRAM_ADDRESS;
      if (playing && decodeRun(now).data.phase === Phase.Running) throw error;
      this.charges.delete(run);
      return;
    }
    this.charges.delete(run);
    say(charge, "ended");
    await Promise.all(
      charge.players.map((player) => this.settlePlayer(run, player).catch(() => {})),
    );
  }
}

/**
 * Looks after the runs that have ended and are back on Solana: a player who
 * is still on the rollup is sent for, and one who is back is paid out and
 * closed. The last of them closes the run.
 */
async function lookHome(watches: ReadonlyMap<Region, Watch>, heller: Heller): Promise<void> {
  const ended = (await runsHeld(solana)).filter(({ data }) => data.phase === Phase.Ended);
  for (const address of home.keys()) {
    if (!ended.some((account) => account.address === address)) home.delete(address);
  }
  for (const account of ended) {
    const charge = home.get(account.address) ?? {
      ...(await chargeOf(account)),
      seen: new Map(),
      back: new Map(),
      asked: new Map(),
    };
    home.set(account.address, charge);
    await attend(charge, async () => {
      const players = await fetchEncodedAccounts(solana, charge.players, {
        commitment: "confirmed",
      });
      // One player who cannot be helped must not keep the others waiting.
      const tried = await Promise.allSettled(
        players.map((player) => bringHome(charge, player, watches, heller)),
      );
      const failed = tried.find((result) => result.status === "rejected");
      if (failed) throw failed.reason;
    });
  }
}

/** Does what one player of an ended run needs next, if it is time for it. */
async function bringHome(
  charge: Ended,
  player: MaybeEncodedAccount,
  watches: ReadonlyMap<Region, Watch>,
  heller: Heller,
): Promise<void> {
  if (!player.exists) return;
  const { address: run, monsters, seen } = charge;
  if (!seen.has(player.address)) seen.set(player.address, Date.now());
  const waited = Date.now() - seen.get(player.address)!;
  if (player.programAddress !== PAWNISHED_PROGRAM_ADDRESS) {
    // Whoever ended the run sent its players after it. This one is not on the way.
    if (waited < 2 * HOME_LOOK_MS) return;
    const watch = watches.get(charge.run.region);
    if (!watch) throw new Error("its rollup does not answer");
    return watch.settlePlayer(run, player.address);
  }
  // The page's own way takes a while from here: it waits for the errand too.
  if (!charge.back.has(player.address)) charge.back.set(player.address, Date.now());
  const home = Date.now() - charge.back.get(player.address)!;
  if (home < CLOSE_GRACE_MS) return;
  const seat = decodePlayerState(player).data;
  const { wallet, rentPayer } = seat;
  const sponsor = await Sponsor.find(PAYER_URL);
  const [walletHeller, errand] = await Promise.all([
    heller.accountOf(wallet),
    errandOf(run, wallet),
  ]);
  const [purse, sheet] = await fetchEncodedAccounts(solana, [walletHeller, errand], {
    commitment: "confirmed",
  });
  // An errand that is back is paid with the player. One that is still out
  // is opened as soon as anyone may, and the player waits for it: their
  // toll refund hangs on it, and the program pays nobody out past it until
  // its time is up. Only one that never comes is left out then.
  const opened = sheet.exists && sheet.programAddress === PAWNISHED_PROGRAM_ADDRESS;
  const closedAt = Number(
    charge.run.startedAt > charge.run.openedAt ? charge.run.startedAt : charge.run.openedAt,
  );
  const givesUpAt = (closedAt + Number(ERRAND_WAIT_SECONDS)) * 1000 + ERRAND_WAIT_MARGIN_MS;
  if (sheet.exists && !opened && Date.now() < givesUpAt) {
    if (Date.now() - (charge.asked.get(player.address) ?? 0) < ERRAND_ASK_MS) return;
    charge.asked.set(player.address, Date.now());
    const watch = watches.get(Region.Private);
    return watch?.freeErrand(errand).catch(() => {});
  }
  // Its address is named whether there is one or not.
  const named = (opened ? await paidWith(errand, wallet) : [errand]).map((address) => ({
    address,
    role: AccountRole.WRITABLE,
  }));
  // After a run that never began, what the hero's arm gave for it goes back in.
  const unused = charge.run.endsAtSlot === 0n && seat.armLeft > 0;
  const arm = unused ? await armWornBy(solana, wallet, player.address) : [];
  const close = await getClosePlayerInstructionAsync({
    run,
    monsters,
    player: player.address,
    contract: await contractOf(wallet, seat.hero),
    record: (await findRecordPda({ wallet }))[0],
    playerRent: rentPayer,
    runRent: charge.run.rentPayer,
    mint: heller.mint,
    walletHeller,
    bag: (await findBagPda({ wallet }))[0],
  });
  await sponsor.send([
    ...(purse.exists ? [] : [await openFor(sponsor.signer, wallet, heller)]),
    { ...close, accounts: [...close.accounts, ...named, ...arm] },
  ]);
  say(charge, `paid out ${wallet}${opened ? " with their errand" : ""}`);
  if (!earnedTicket(seat)) return;
  // The payout does not wait for it. If this fails, the game's page writes
  // it out the next time the wallet comes by.
  const found = { gear: seat.find, run: charge.address };
  const ticket = await writeTicket(sponsor.signer, wallet, seat.hero, found);
  await sponsor.send([ticket.instruction]);
  say(charge, `wrote out a pawn ticket for ${wallet}`);
}

/**
 * Clears away the errands that were left behind on Solana: one whose
 * player left the lobby or was paid out without it is closed, and its rent
 * goes to whoever paid it.
 */
async function sweepErrands(): Promise<void> {
  const found = await solana
    .getProgramAccounts(PAWNISHED_PROGRAM_ADDRESS, {
      encoding: "base64",
      commitment: "confirmed",
      filters: [
        {
          memcmp: {
            offset: 0n,
            bytes: getBase58Decoder().decode(ERRAND_DISCRIMINATOR) as Base58EncodedBytes,
            encoding: "base58",
          },
        },
      ],
    })
    .send();
  // One written by an older build of the program is not ours to read.
  const errands = found.flatMap(({ pubkey, account }) => {
    try {
      return [decodeErrand(parseBase64RpcAccount(pubkey, account))];
    } catch {
      return [];
    }
  });
  const players = await Promise.all(
    errands.map(async ({ data }) => (await findPlayerPda(data))[0]),
  );
  const seats = await fetchEncodedAccounts(solana, players, { commitment: "confirmed" });
  // One whose player is still to be paid is paid with them, and stays.
  const left = errands.flatMap((errand, i) => (seats[i].exists ? [] : [{ errand, i }]));
  if (left.length === 0) return;
  const sponsor = await Sponsor.find(PAYER_URL);
  for (const {
    errand: { address: errand, data },
    i,
  } of left) {
    const drop = getDropErrandInstruction({ errand, player: players[i], rent: data.rentPayer });
    await sponsor.send([drop]).then(
      () => console.log(`closed the errand ${errand}`),
      (error) => console.warn(`could not close the errand ${errand}:`, error),
    );
  }
}

/**
 * Whoever closed their HELLER account meanwhile gets a plain one to be paid
 * into: not through the faucet, which would hand them its gift as well.
 */
function openFor(payer: TransactionSigner, wallet: Address, heller: Heller) {
  return getCreateAssociatedTokenIdempotentInstructionAsync({
    payer,
    owner: wallet,
    mint: heller.mint,
  });
}

/**
 * Sends the players of a lobby that was walked away from out of it: their
 * purses go back to their own wallets, what they packed back into their
 * bags, and the rent to whoever paid it.
 */
async function sweepLobbies(heller: Heller): Promise<void> {
  const lobbies = (await runsHeld(solana)).filter(
    ({ data }) =>
      data.phase === Phase.Lobby && Date.now() >= Number(data.openedAt) * 1000 + ABANDONED_MS,
  );
  if (lobbies.length === 0) return;
  const sponsor = await Sponsor.find(PAYER_URL);
  for (const { address: run, data } of lobbies) {
    for (const wallet of seated(data)) {
      try {
        const [player] = await findPlayerPda({ run, wallet });
        const [seat] = await fetchEncodedAccounts(solana, [player], { commitment: "confirmed" });
        if (!seat.exists) continue;
        const { rentPayer: playerRent, armLeft } = decodePlayerState(seat).data;
        const walletHeller = await heller.accountOf(wallet);
        const [purse] = await fetchEncodedAccounts(solana, [walletHeller], {
          commitment: "confirmed",
        });
        const leave = await getLeaveLobbyInstructionAsync({
          leaver: key,
          run,
          player,
          playerRent,
          runRent: data.rentPayer,
          walletHeller,
          bag: (await findBagPda({ wallet }))[0],
        });
        const arm = armLeft ? await armWornBy(solana, wallet, player) : [];
        await sponsor.send([
          ...(purse.exists ? [] : [await openFor(sponsor.signer, wallet, heller)]),
          { ...leave, accounts: [...leave.accounts, ...arm] },
        ]);
        console.log(`sent ${wallet} home from the abandoned lobby ${run}`);
      } catch (error) {
        console.warn(`could not empty the lobby ${run}:`, error);
      }
    }
  }
}

const heller = await firstAnswer("Solana", () => Heller.find());
const watches = new Map<Region, Watch>();
for (const region of [Region.Asia, Region.Europe, Region.America, Region.Private]) {
  void Watch.open(region).then((watch) => watches.set(region, watch));
}
console.log(`cranking as ${key.address}, paying through ${PAYER_URL}`);
let sweptAt = 0;
for (;;) {
  await lookHome(watches, heller).catch((error) => console.warn("home look failed:", error));
  if (Date.now() - sweptAt >= SWEEP_MS) {
    sweptAt = Date.now();
    await sweepErrands().catch((error) => console.warn("errand sweep failed:", error));
    await sweepLobbies(heller).catch((error) => console.warn("lobby sweep failed:", error));
  }
  await sleep(HOME_LOOK_MS);
}
