import {
  AccountRole,
  createSolanaRpc,
  fetchEncodedAccount,
  isSome,
  type AccountMeta,
  type Address,
  type Instruction,
  type KeyPairSigner,
  type MaybeEncodedAccount,
} from "@solana/kit";
import {
  ATTACK_SLOTS,
  CALL_IN_PERCENT,
  decodeMonsters,
  decodePlayerState,
  decodeRun,
  Direction,
  findMonstersPda,
  findPlayerPda,
  findRunPda,
  getAttackInstruction,
  getBeginRunInstruction,
  getBorrowInstruction,
  getClosePlayerInstructionAsync,
  getCreateRunInstructionAsync,
  getDelegatePlayerInstructionAsync,
  getLeaveRunInstruction,
  getMovePlayerInstruction,
  getSettlePlayerInstruction,
  getSettleRunInstruction,
  getStartRunInstructionAsync,
  getTickRunInstruction,
  H_E_L_L_E_R as HELLER,
  Hero,
  INTEREST_BPS_PER_SECOND,
  LOAN_FEE_PERCENT,
  LOAN_PURSES,
  PAWNBOUND_ERROR__NOT_OVER,
  PAWNBOUND_ERROR__NOT_STARTING,
  PAWNBOUND_ERROR__TICKS_BEHIND,
  PAWNBOUND_PROGRAM_ADDRESS,
  Phase,
  PLAYER_HEALTH,
  RoomSize,
  SLIME_DROP_PERCENT,
  SLOTS_PER_SECOND,
  SOLO_TOLL_PERCENT,
  STEP_SLOTS,
  TICK_SLOTS,
  TOLL_END_PERCENT,
  TOLL_START_PERCENT,
  type Monster,
  type Monsters,
  type PlayerState,
  type Run,
} from "../generated";
import { ahead, type Floor } from "../game/floor";
import { nearestRegion, ROLLUPS, SOLANA } from "./endpoints";
import { Refused } from "./errors";
import type { Heller } from "./heller";
import { Rollup } from "./rollup";
import type { Sponsor } from "./sponsor";

export type Stage = "idle" | "entering" | "playing" | "leaving" | "over";

/** Remembers the run across a reload of the page. */
export type Memory = { get(): Address | null; set(run: Address | null): void };

/** What a run stakes. */
const PURSE = 25n * HELLER;
const MS_PER_SLOT = 1000 / Number(SLOTS_PER_SECOND);
/** How long we give the rollup and Solana to show an account. */
const PATIENCE_MS = 60_000;
/**
 * Our slot clock can be a few slots ahead of the rollup's. A tick sent that
 * early would find nothing to do, so ticks go out this much after they fall due.
 */
const TICK_MARGIN_SLOTS = 3;

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * How long a run lasts, how far into it the gate opens and how long it is
 * from one call on the loans to the next, as the program has them.
 */
function runSlots(room: RoomSize): number {
  const seconds = room === RoomSize.Solo || room === RoomSize.Duel ? 180 : 300;
  return seconds * Number(SLOTS_PER_SECOND);
}
function gateSlots(room: RoomSize): number {
  const percent = room === RoomSize.Solo || room === RoomSize.Duel ? 40 : 30;
  return (runSlots(room) * percent) / 100;
}
function callInSlots(room: RoomSize): number {
  return (runSlots(room) * Number(CALL_IN_PERCENT)) / 100;
}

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
  /** What a slime pays now, and what it pays with this loan. */
  drop: bigint;
  dropWithLoan: bigint;
};

/** What walking out through the gate comes to right now, in HELLER. */
export type WayOut = {
  toll: bigint;
  debt: bigint;
  /** What the hero takes home. Below zero, it is what they are short. */
  home: bigint;
};

/**
 * One run as the player lives it: opening it on Solana, playing it on the
 * rollup and bringing it home. `run`, `monsters` and `player` are what the
 * chain says; `hero` is where the player sees themselves, which is one or
 * two steps ahead of it.
 */
export class Session {
  stage: Stage = "idle";
  /** One line for the player about what is going on. */
  note = "";
  run?: Run;
  monsters?: Monsters;
  player?: PlayerState;
  room?: RoomSize;
  floor?: Floor;
  hero = { x: 0, y: 0 };
  facing = Direction.Down;
  /** The HELLER in the player's wallet, once it has been counted. */
  pocket?: bigint;
  /** What the last run paid back into the wallet, once it is closed. */
  broughtHome?: bigint;
  /** What the gate and the Usurer took from a hero who walked out. */
  paid?: { toll: bigint; loan: bigint };

  private readonly solana = createSolanaRpc(SOLANA);
  private rollup?: Rollup;
  private at?: { run: Address; monsters: Address; player: Address };
  private beat?: ReturnType<typeof setInterval>;
  /** The number of our last step or swing. */
  private action = 0;
  /** When the hero may act again, on the page's clock. */
  private readyAt = 0;
  private underway = 0;
  private astray = false;
  private ticksSent = 0;
  private signing = false;

  constructor(
    private readonly wallet: KeyPairSigner,
    private readonly sponsor: Sponsor,
    private readonly heller: Heller,
    private readonly memory: Memory,
    private readonly floorOf: (room: RoomSize) => Floor,
  ) {}

  /** Opens a solo run and walks in. */
  async enter(): Promise<void> {
    if (this.stage !== "idle" && this.stage !== "over") return;
    this.stage = "entering";
    await this.attempt(async () => {
      // A run that broke off has to be brought home before the next one.
      if (await this.pickUp()) return;

      const payer = this.sponsor.signer;
      if ((await this.count()) < PURSE) {
        this.note = "The Usurer fronts you a purse…";
        await this.sponsor.send(await this.heller.claim(payer, this.wallet));
        await this.count();
      }

      this.note = "Finding the nearest rollup…";
      const region = await nearestRegion();
      const runId = BigInt(Date.now());
      const [run] = await findRunPda({ wallet: this.wallet.address, runId });
      const [player] = await findPlayerPda({ run, wallet: this.wallet.address });

      this.note = "Opening the Old Mint…";
      // Remembered first: the page may be closed while the transaction is on its way.
      this.memory.set(run);
      await this.sponsor.send(
        await getCreateRunInstructionAsync({
          payer,
          wallet: this.wallet,
          runId,
          room: RoomSize.Solo,
          region,
          purse: PURSE,
          hero: Hero.Garrick,
          mint: this.heller.mint,
          walletHeller: await this.heller.accountOf(this.wallet.address),
        }),
        await getStartRunInstructionAsync({ payer, caller: this.wallet, run }),
        await getDelegatePlayerInstructionAsync({ payer, run, player }),
      );
      await this.play(run);
    });
  }

  /**
   * For when the page opens: counts the wallet's HELLER and picks up the run
   * the page was in before it was reloaded, if any.
   */
  async resume(): Promise<void> {
    if (this.stage !== "idle") return;
    this.stage = "entering";
    await this.attempt(async () => {
      await this.count();
      if (!(await this.pickUp())) this.stage = "idle";
    });
  }

  /** Looks into the wallet. */
  private async count(): Promise<bigint> {
    return (this.pocket = await this.heller.held(this.wallet.address));
  }

  /** Goes back into the remembered run. False if there is none, or it never came to be. */
  private async pickUp(): Promise<boolean> {
    const run = this.memory.get();
    if (!run) return false;
    this.note = "Back to your run…";
    if (!(await this.atHome(run)).exists) {
      this.memory.set(null);
      this.note = "";
      return false;
    }
    await this.play(run);
    return true;
  }

  /** Seconds until time is up. */
  secondsLeft(): number {
    if (!this.run || !this.rollup || this.run.phase !== Phase.Running) return 0;
    return Math.max(
      0,
      (Number(this.run.endsAtSlot) - this.rollup.slot()) / Number(SLOTS_PER_SECOND),
    );
  }

  /** Health left, in tenths of a heart. */
  health(): number {
    const taken = this.player && this.monsters ? this.monsters.damage[this.player.seat] : 0;
    return Math.max(0, PLAYER_HEALTH - taken);
  }

  /** What the hero carries: the purse, what their kills paid and what is left of a loan. */
  carried(): bigint {
    const { run, player } = this;
    if (!run || !player) return 0n;
    const fee = (player.borrowed * LOAN_FEE_PERCENT) / 100n;
    return run.purse + player.heller + player.borrowed - fee;
  }

  /** What the hero owes the Usurer right now. */
  debt(): bigint {
    const { run, player, rollup } = this;
    return run && player && rollup ? this.debtAt(run, player, rollup.slot()) : 0n;
  }

  /** Interest until the gate opens. From then on the debt doubles at every call. */
  private debtAt(run: Run, player: PlayerState, slot: number): bigint {
    const gate = this.gateOpensAt(run);
    const calls = Math.floor(Math.max(0, slot - gate) / callInSlots(run.room));
    return (
      grown(player.borrowed, Math.min(slot, gate) - Number(player.borrowedAtSlot)) << BigInt(calls)
    );
  }

  /** The toll at a slot: it falls in a straight line from the gate's opening until time is up. */
  private tollAt(run: Run, slot: number): bigint {
    const share = run.room === RoomSize.Solo ? SOLO_TOLL_PERCENT : 100n;
    const start = (run.purse * TOLL_START_PERCENT * share) / 10_000n;
    const end = (run.purse * TOLL_END_PERCENT * share) / 10_000n;
    const [gate, ends] = [this.gateOpensAt(run), Number(run.endsAtSlot)];
    const openFor = Math.floor(Math.min(Math.max(slot, gate), ends)) - gate;
    return start - ((start - end) * BigInt(openFor)) / BigInt(ends - gate);
  }

  /** Seconds until the gate opens. Zero once it is open. */
  gateOpensIn(): number {
    const { run, rollup } = this;
    if (!run || !rollup) return 0;
    return Math.max(0, (this.gateOpensAt(run) - rollup.slot()) / Number(SLOTS_PER_SECOND));
  }

  /** The toll right now. */
  toll(): bigint {
    const { run, rollup } = this;
    return run && rollup ? this.tollAt(run, rollup.slot()) : 0n;
  }

  /** Seconds until a debt next doubles, if the Usurer calls again before time is up. */
  nextCallIn(): number | undefined {
    const { run, rollup } = this;
    if (!run || !rollup || this.debt() === 0n) return undefined;
    const every = callInSlots(run.room);
    const since = rollup.slot() - this.gateOpensAt(run);
    const next = this.gateOpensAt(run) + (Math.floor(Math.max(0, since) / every) + 1) * every;
    return next < Number(run.endsAtSlot)
      ? (next - rollup.slot()) / Number(SLOTS_PER_SECOND)
      : undefined;
  }

  /** Whether the Usurer is out for this hero: their debt has crossed the red line. */
  hunted(): boolean {
    const { monsters, player } = this;
    const prey = monsters?.usurer.prey;
    return !!player && !!prey && isSome(prey) && prey.value === player.seat;
  }

  /** Whether he caught them. */
  seized(): boolean {
    return !!this.player && !!this.monsters?.seized[this.player.seat];
  }

  /** Whether the hero stands in front of the gate, as the chain has them. */
  atGate(): boolean {
    const { player, floor } = this;
    return this.stage === "playing" && !!player && !!floor && floor.atGate(player.x, player.y);
  }

  /** What leaving would come to, for a living hero at the open gate. */
  wayOut(): WayOut | undefined {
    const { run, player, rollup } = this;
    if (!run || !player || !rollup || !this.atGate() || this.health() === 0) return undefined;
    if (this.gateOpensIn() > 0 || player.leftAtSlot > 0n) return undefined;
    const [toll, debt] = [this.toll(), this.debt()];
    return { toll, debt, home: this.carried() - debt - toll };
  }

  /** Pays the toll and the debt and walks out. The chain says when it is done: `leftAtSlot` is set. */
  walkOut(): void {
    const out = this.wayOut();
    if (this.signing || !out || out.home < 0n) return;
    this.signing = true;
    const { run, monsters, player } = this.at!;
    // Our clock and the rollup's can be a moment apart, so the toll of a
    // second ago is still a deal. A debt that has doubled meanwhile is not.
    const slack = this.tollAt(this.run!, this.rollup!.slot() - Number(SLOTS_PER_SECOND)) - out.toll;
    const minHome = out.home > slack ? out.home - slack : 0n;
    // The gate wants the monsters level with the clock, so their tick goes first.
    this.rollup!.send(
      this.tick(),
      getLeaveRunInstruction({ wallet: this.wallet, run, monsters, player, minHome }),
    )
      // If the gate stays shut, it can be tried again.
      .catch((error) => console.warn(error))
      .finally(() => (this.signing = false));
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
    const drop = (stake: bigint) => (stake * SLIME_DROP_PERCENT) / 100n;
    return [run.purse, LOAN_PURSES * run.purse].map((amount) => ({
      amount,
      paid: amount - (amount * LOAN_FEE_PERCENT) / 100n,
      owedAtGate: grown(amount, untilGate),
      drop: drop(run.purse),
      dropWithLoan: drop(run.purse + amount),
    }));
  }

  /** Signs for a loan. The chain says when it is done: `player.borrowed` is set. */
  borrow(amount: bigint): void {
    if (this.signing || !this.offers().some((offer) => offer.amount === amount)) return;
    this.signing = true;
    const { run, monsters, player } = this.at!;
    this.rollup!.send(getBorrowInstruction({ wallet: this.wallet, run, monsters, player, amount }))
      // If he turns it down, the offer is still on the table to ask again.
      .catch((error) => console.warn(error))
      .finally(() => (this.signing = false));
  }

  /** The living monster on a tile. */
  monsterAt(x: number, y: number): Monster | undefined {
    return this.monsters?.list.find((m) => m.health > 0 && m.x === x && m.y === y);
  }

  /**
   * Walks one tile if the hero is free to. The hero moves at once and the
   * rollup hears of it after; returns whether they moved.
   */
  step(direction: Direction): boolean {
    if (!this.canAct()) return false;
    this.facing = direction;
    const to = ahead(this.hero.x, this.hero.y, direction);
    if (this.floor!.isWall(to.x, to.y) || this.monsterAt(to.x, to.y)) return false;
    this.hero = to;
    const { run, monsters, player } = this.at!;
    this.act(STEP_SLOTS, (number) =>
      getMovePlayerInstruction({ wallet: this.wallet, run, monsters, player, direction, number }),
    );
    return true;
  }

  /**
   * Swings at the tile the hero faces. Says whether the swing struck a
   * monster or missed, or nothing if the hero was not free to swing.
   */
  swing(): "struck" | "missed" | undefined {
    if (!this.canAct()) return undefined;
    const to = ahead(this.hero.x, this.hero.y, this.facing);
    if (!this.monsterAt(to.x, to.y)) {
      // A swing at nothing would be turned down, so it only costs the time.
      this.readyAt = performance.now() + Number(ATTACK_SLOTS) * MS_PER_SLOT;
      return "missed";
    }
    const { run, monsters, player } = this.at!;
    const direction = this.facing;
    this.act(ATTACK_SLOTS, (number) => {
      const attack = getAttackInstruction({
        wallet: this.wallet,
        run,
        monsters,
        player,
        direction,
        number,
      });
      return { ...attack, accounts: [...attack.accounts, ...this.players(AccountRole.READONLY)] };
    });
    return "struck";
  }

  private canAct(): boolean {
    const inside = this.stage === "playing" && !this.player?.leftAtSlot;
    return inside && this.health() > 0 && performance.now() >= this.readyAt;
  }

  /**
   * Sends a step or a swing and books the time it takes, as the program
   * does. If one is turned down, the hero goes back to where the chain has them.
   */
  private act(slots: bigint, build: (number: number) => Instruction): void {
    this.action += 1;
    this.readyAt = Math.max(this.readyAt, performance.now()) + Number(slots) * MS_PER_SLOT;
    this.underway += 1;
    this.rollup!.send(build(this.action))
      .catch(() => (this.astray = true))
      .finally(() => {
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
    // Solo for now, so the only player is ours.
    return [{ address: this.at!.player, role }];
  }

  /** Follows the run on its rollup, from wherever it has got to. */
  private async play(run: Address): Promise<void> {
    const [[monsters], [player]] = await Promise.all([
      findMonstersPda({ run }),
      findPlayerPda({ run, wallet: this.wallet.address }),
    ]);
    this.at = { run, monsters, player };
    this.run = this.monsters = this.player = undefined;
    this.broughtHome = this.paid = undefined;
    this.signing = false;
    this.ticksSent = this.readyAt = this.underway = 0;
    this.astray = false;

    // Solana's nodes do not all show a new account at the same moment.
    const home = await this.eventually(async () => {
      const account = await this.atHome(run);
      return account.exists ? account : undefined;
    });
    const region = decodeRun(home).data.region;
    this.rollup = await Rollup.open(ROLLUPS[region], this.wallet);
    if (home.programAddress === PAWNBOUND_PROGRAM_ADDRESS) return this.wrapUp();

    this.note = "Walking down…";
    const rollup = this.rollup;
    const arrived = await this.eventually(async () => {
      const account = await rollup.fetch(run);
      return account.exists && account.programAddress === PAWNBOUND_PROGRAM_ADDRESS
        ? decodeRun(account).data
        : undefined;
    });
    this.room = arrived.room;
    this.floor = this.floorOf(arrived.room);
    if (arrived.phase === Phase.Ended) return this.wrapUp();
    if (arrived.phase === Phase.Starting) {
      const begin = getBeginRunInstruction({ run, monsters });
      await this.eventually(() =>
        rollup
          .send({ ...begin, accounts: [...begin.accounts, ...this.players(AccountRole.WRITABLE)] })
          .then(
            () => true,
            // Someone else was quicker, which is just as good.
            (error) => error instanceof Refused && error.code === PAWNBOUND_ERROR__NOT_STARTING,
          ),
      );
    }

    rollup.watch(run, (account) => (this.run = decodeRun(account).data));
    rollup.watch(monsters, (account) => (this.monsters = decodeMonsters(account).data));
    rollup.watch(player, (account) => (this.player = decodePlayerState(account).data));
    const hero = await this.eventually(async () =>
      this.run && this.monsters ? this.player : undefined,
    );

    this.hero = { x: hero.x, y: hero.y };
    this.action = hero.lastAction;
    this.stage = "playing";
    this.note = "";
    this.beat = setInterval(() => this.pulse(), 20);
  }

  /** What has to happen on its own while a run is played. */
  private pulse(): void {
    const { run, monsters, rollup } = this;
    if (!run || !monsters || !rollup || this.stage !== "playing") return;
    // Alone down there, a hero who has fallen or walked out ends the run as well.
    if (
      run.phase === Phase.Ended ||
      rollup.slot() >= Number(run.endsAtSlot) ||
      this.health() === 0 ||
      this.player?.leftAtSlot
    ) {
      void this.attempt(() => this.wrapUp());
      return;
    }
    // Until a crank does it, each player's page keeps the monsters moving.
    const sinceBegin = rollup.slot() - TICK_MARGIN_SLOTS - this.beganAt(run);
    const due = Math.floor(sinceBegin / Number(TICK_SLOTS));
    if (due > Math.max(this.ticksSent, monsters.ticks)) {
      this.ticksSent = due;
      rollup.send(this.tick()).catch(() => {});
    }
  }

  /** The rollup slots at which a run began and at which its gate opens. */
  private beganAt(run: Run): number {
    return Number(run.endsAtSlot) - runSlots(run.room);
  }

  private gateOpensAt(run: Run): number {
    return this.beganAt(run) + gateSlots(run.room);
  }

  private tick() {
    const { run, monsters } = this.at!;
    const tick = getTickRunInstruction({ run, monsters });
    return { ...tick, accounts: [...tick.accounts, ...this.players(AccountRole.READONLY)] };
  }

  /** Ends the run on the rollup, waits for it on Solana and closes it there. */
  private async wrapUp(): Promise<void> {
    this.stage = "leaving";
    this.note = this.player?.leftAtSlot
      ? "Out through the gate…"
      : this.seized()
        ? "The Usurer takes his due…"
        : "The gate closes…";
    clearInterval(this.beat);
    const { run, monsters, player } = this.at!;
    const rollup = this.rollup!;

    const settle = getSettleRunInstruction({ payer: this.wallet, run, monsters });
    const settleRun = {
      ...settle,
      accounts: [...settle.accounts, ...this.players(AccountRole.READONLY)],
    };
    await this.bringHome(run, async () => {
      try {
        await rollup.send(settleRun);
      } catch (error) {
        const code = error instanceof Refused ? error.code : undefined;
        if (code === PAWNBOUND_ERROR__TICKS_BEHIND) await rollup.send(this.tick()).catch(() => {});
        // Anything but "not yet" means it has ended already and is on its way.
        return code !== PAWNBOUND_ERROR__TICKS_BEHIND && code !== PAWNBOUND_ERROR__NOT_OVER;
      }
      return true;
    });

    this.note = "Counting your coins…";
    const settlePlayer = getSettlePlayerInstruction({ payer: this.wallet, run, player });
    await this.bringHome(player, () =>
      rollup.send(settlePlayer).then(
        () => true,
        () => true,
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
      const { rentPayer: playerRent, borrowed, leftAtSlot } = this.player;
      if (leftAtSlot > 0n) {
        const left = Number(leftAtSlot);
        const fee = (borrowed * LOAN_FEE_PERCENT) / 100n;
        this.paid = {
          toll: this.tollAt(this.run, left),
          loan: this.debtAt(this.run, this.player, left) - borrowed + fee,
        };
      }
      const before = await this.count();
      await this.sponsor.send(
        await getClosePlayerInstructionAsync({
          run,
          monsters,
          player,
          playerRent,
          runRent,
          mint: this.heller.mint,
          walletHeller: await this.heller.accountOf(this.wallet.address),
        }),
      );
      this.broughtHome = (await this.count()) - before;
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
    });
  }

  /** Whether an account is back on Solana in our program's hands, or gone. */
  private async isHome(address: Address): Promise<boolean> {
    const account = await this.atHome(address);
    return !account.exists || account.programAddress === PAWNBOUND_PROGRAM_ADDRESS;
  }

  /** An account as Solana has it. */
  private atHome(address: Address): Promise<MaybeEncodedAccount> {
    return fetchEncodedAccount(this.solana, address, { commitment: "confirmed" });
  }

  private forget(): void {
    this.memory.set(null);
    this.rollup?.close();
    this.rollup = undefined;
  }

  /** Asks until there is an answer. Chains take a moment to show things. */
  private async eventually<T>(ask: () => Promise<T | undefined | false>): Promise<T> {
    const deadline = performance.now() + PATIENCE_MS;
    for (;;) {
      const answer = await ask();
      if (answer !== undefined && answer !== false) return answer;
      if (performance.now() > deadline) throw new Error("The chain did not answer in time.");
      await sleep(300);
    }
  }

  /** Runs one leg of the journey; if it fails, says so and lets the player try again. */
  private async attempt(leg: () => Promise<void>): Promise<void> {
    try {
      await leg();
    } catch (error) {
      console.error(error);
      clearInterval(this.beat);
      this.rollup?.close();
      this.rollup = undefined;
      this.stage = "idle";
      this.note = error instanceof Error ? error.message : String(error);
    }
  }
}
