use anchor_lang::prelude::*;

#[constant]
pub const RUN_SEED: &[u8] = b"run";

#[constant]
pub const PLAYER_SEED: &[u8] = b"player";

#[constant]
pub const MONSTERS_SEED: &[u8] = b"monsters";

#[constant]
pub const BANK_SEED: &[u8] = b"bank";

#[constant]
pub const VAULT_SEED: &[u8] = b"vault";

#[constant]
pub const FAUCET_SEED: &[u8] = b"faucet";

#[constant]
pub const ESCROW_SEED: &[u8] = b"escrow";

/// A debtor's contract with the Usurer: `[CONTRACT_SEED, wallet, hero]`.
#[constant]
pub const CONTRACT_SEED: &[u8] = b"debtor";

/// A wallet's record over all its runs: `[RECORD_SEED, wallet]`.
#[constant]
pub const RECORD_SEED: &[u8] = b"record";

/// The Usurer's errand for one player in one run: `[ERRAND_SEED, run, wallet]`.
#[constant]
pub const ERRAND_SEED: &[u8] = b"errand";
/// What a wallet was last asked, and what came of it: `[ASKED_SEED, wallet]`.
#[constant]
pub const ASKED_SEED: &[u8] = b"errand_note";

/// Whoever does their errand gets their toll back from him, up to this
/// share of the purse. It is never more than they paid at the gate.
#[constant]
pub const ERRAND_REFUND_PERCENT: u64 = 10;

/// What "home with half again" means: this share of the purse, or more.
#[constant]
pub const ERRAND_PROFIT_PERCENT: u64 = 150;
/// The kills an errand asks for in a short run and in a long one, and how
/// many of them must be of what flies.
#[constant]
pub const ERRAND_KILLS: u16 = 10;
#[constant]
pub const LONG_ERRAND_KILLS: u16 = 14;
#[constant]
pub const ERRAND_FLIERS: u8 = 4;
#[constant]
pub const LONG_ERRAND_FLIERS: u8 = 6;
/// The plate an errand asks a hero to sell the Merchant, as what he pays
/// for it against the purse, in percent.
#[constant]
pub const ERRAND_PLATE_PERCENT: u64 = 20;

/// Ten minutes after it was sealed anyone may open an errand: no run lasts
/// that long.
#[constant]
pub const ERRAND_SEALED_SECONDS: i64 = 600;

/// A player whose errand is still out on the private rollup this long
/// after their lobby closed is paid without it. By then the longest run is
/// over, and an errand left unsealed has been sealed and opened.
#[constant]
pub const ERRAND_WAIT_SECONDS: i64 = 1200;

/// What a wallet has bought in town and not yet used up: `[BAG_SEED, wallet]`.
#[constant]
pub const BAG_SEED: &[u8] = b"bag";

/// What the Merchant in town takes for a potion of any kind, and for each
/// of his wares in the order of `Ware`. No ware is cheaper here than at his
/// stall in a run with the common purse.
#[constant]
pub const TOWN_POTION_PRICE: u64 = 4 * HELLER;
#[constant]
pub const TOWN_WARE_PRICE: [u64; 4] = [4 * HELLER, 5 * HELLER, 10 * HELLER, 4 * HELLER];
/// The most of one kind the Merchant sells into a bag.
#[constant]
pub const BAG_MOST: u8 = 9;

/// The largest room. Every run reserves this many seats.
pub const MAX_SEATS: usize = 8;

/// HELLER has 6 decimals; amounts on chain are always whole base units.
#[constant]
pub const HELLER_DECIMALS: u8 = 6;

#[constant]
pub const HELLER: u64 = 1_000_000;

/// The faucet fills a wallet up to this much.
#[constant]
pub const FAUCET_HELLER: u64 = 50 * HELLER;

/// Only a wallet that holds less than this may go to the faucet.
#[constant]
pub const FAUCET_FLOOR: u64 = 25 * HELLER;

/// The team's fee payer. The faucet pays out only in transactions it pays
/// for, so the allowance the payer service gives each visitor holds for the
/// free coins too: without it a script could empty the faucet over fresh
/// keys, and nobody new would get a purse.
#[cfg(not(feature = "localnet"))]
pub const HOUSE: Pubkey = pubkey!("Cz7HWhYY7Kd46aNQx8KL6qRYXQtQ5RE82TBwWHnPJRhV");
/// In the local build the tests' team, whose key is made from a known seed.
#[cfg(feature = "localnet")]
pub const HOUSE: Pubkey = pubkey!("GmaDrppBC7P5ARKV8g3djiwP89vz1jLK23V2GBjuAEGB");

/// The purses a host can choose from. Everyone in the room stakes the same.
pub const PURSES: [u64; 3] = [10 * HELLER, 25 * HELLER, 50 * HELLER];

/// After this, anyone may start a lobby, so a host who walks off can't
/// keep the others waiting.
#[constant]
pub const LOBBY_SECONDS: i64 = 30;

/// A lobby still open this long after it was opened has been walked away
/// from: anyone may then send its players' purses back to their wallets.
#[constant]
pub const LOBBY_ABANDONED_SECONDS: i64 = 600;

/// A closed lobby has this long to get everyone to the rollup and begin.
/// After that anyone may call the run off, so nobody's seat is stuck there.
#[constant]
pub const START_SECONDS: i64 = 60;

/// How long a run lasts, in seconds: a room for one or two, and a room
/// for four or eight.
#[constant]
pub const RUN_SECONDS: u64 = 180;
#[constant]
pub const LONG_RUN_SECONDS: u64 = 300;

/// How far into a run the gate opens, in percent of it. Larger rooms open
/// sooner, so more of their players get out.
#[constant]
pub const GATE_PERCENT: u64 = 40;
#[constant]
pub const LONG_GATE_PERCENT: u64 = 30;

/// How many kills pay in full before a run's monsters have left all their
/// dust, in the order of `RoomSize`. More of them wait on a map than that,
/// so a dungeon is never empty, but they do not make a run pay more.
#[constant]
pub const PAID_KILLS: [u64; 4] = [7, 7, 17, 24];

/// The hits a dungeon's master takes, in the order of `RoomSize`. Three to
/// a third of them, so that he spills a fragment at each. A hero alone
/// meets a weaker one.
#[constant]
pub const MASTER_HEALTH: [u8; 4] = [12, 18, 30, 48];

/// MagicBlock's rollups make a block every 10 ms. Everything that happens
/// during a run is timed in rollup slots.
#[constant]
pub const SLOTS_PER_SECOND: u64 = 100;

/// Players walk 5 tiles a second.
#[constant]
pub const STEP_SLOTS: u64 = SLOTS_PER_SECOND / 5;

/// A swing of a sword takes as long as two steps. See `Hero::swing_slots`
/// for the other weapons.
#[constant]
pub const ATTACK_SLOTS: u64 = 2 * STEP_SLOTS;

/// How much too early a step or a swing may arrive, so network jitter doesn't
/// make play stutter. It counts against the next one, so nobody gets faster.
#[constant]
pub const EARLY_SLOTS: u64 = STEP_SLOTS / 2;

/// Monsters act once per tick, four times a second.
#[constant]
pub const TICK_SLOTS: u64 = SLOTS_PER_SECOND / 4;

/// A late call catches up this many ticks at most, so it can never run out
/// of compute: the heaviest three ticks of a full room take under 170,000
/// units. That fits a call that asks for no more than the 200,000 every
/// call gets, with room to spare, and the page and the crank ask for twice
/// that. The next call does the rest.
#[constant]
pub const MAX_TICKS_PER_CALL: u32 = 3;

/// Nothing attacks in the first three seconds of a run.
#[constant]
pub const CALM_TICKS: u32 = 12;

/// The most monsters a map can hold, the Usurer's hounds among them.
pub const MAX_MONSTERS: usize = 49;

/// The places at the end of the list that are kept for his hounds.
#[constant]
pub const MAX_HOUNDS: u8 = 8;

/// When time is up the run is not over yet: the Usurer looses his hounds,
/// and whoever is still inside has this long to reach the gate, in seconds.
/// A hero alone and a duel get less of it than a larger room. The longest
/// walk to a gate is twenty seconds on the largest map and under ten on the
/// smallest, so whoever starts running when time is up gets out.
#[constant]
pub const OVERTIME_SECONDS: u64 = 45;
#[constant]
pub const LONG_OVERTIME_SECONDS: u64 = 60;

/// The hounds come in this many waves, spread evenly over that time. A wave
/// is this many hounds and this many more for every hero still inside, as
/// far as there are places. From the second wave on they run faster, and
/// no blow hurts them once the last is out.
#[constant]
pub const HOUND_WAVES: u8 = 3;
pub const HOUND_PACK: usize = 4;
pub const HOUNDS_A_HERO: usize = 2;

/// A hound: the hits it takes, how far off it scents a hero (the whole map
/// over), the ticks between two steps of the first wave and of the later
/// ones, how far it leaps and what its bite costs.
#[constant]
pub const HOUND_HEALTH: u8 = 2;
pub const HOUND_SIGHT: u8 = 120;
#[constant]
pub const HOUND_STEP_TICKS: u32 = 2;
#[constant]
pub const FAST_HOUND_STEP_TICKS: u32 = 1;
#[constant]
pub const HOUND_REACH: u8 = 3;
#[constant]
pub const HOUND_HIT: u16 = HEART * 3 / 2;
#[constant]
pub const HOUND_WINDUP_TICKS: u8 = 2;
/// It rests a second after a leap, so one hound alone takes about six
/// seconds over a hero in full health: time enough to turn on it or run.
#[constant]
pub const HOUND_REST_TICKS: u8 = 4;
/// A hound's step that brings it no nearer to its prey counts this much
/// against it, and one that does takes one off again.
pub const HOUND_ASTRAY: u8 = 3;
/// At this count a hound has lost its prey behind a wall, and comes out of
/// another lair that no hero can see.
pub const HOUND_LOST: u8 = 12;
/// How many of the nearest lairs it may come out of.
pub const HOUND_LAIRS: usize = 3;

/// The most places on a map where a chest may stand, and the most chests a
/// run puts out.
pub const MAX_CHEST_SPOTS: usize = 24;

pub const MAX_CHESTS: usize = 8;

/// Opening a chest takes a second and a half, in which its finder can
/// neither walk nor swing. It holds the dust of one slime, as a slime
/// leaves it at the start of a run, and this many fragments of one colour.
#[constant]
pub const CHEST_SLOTS: u64 = 3 * SLOTS_PER_SECOND / 2;

#[constant]
pub const CHEST_FRAGMENTS: u8 = 2;

/// The most places on a map where a slime may wait.
pub const MAX_LAIRS: usize = 48;

/// A dead slime wakes again after twelve seconds, somewhere else.
#[constant]
pub const RESPAWN_TICKS: u8 = 48;

/// Nothing wakes this close to a hero, or to the gate.
#[constant]
pub const WAKE_DISTANCE: u8 = 6;

/// The dungeon feeds on debt: with every hero in the room borrowed to the
/// limit, the dead come back this much faster, in percent. No more than
/// that, so nobody borrows just to spoil the room for the others.
#[constant]
pub const DEBT_STIR_PERCENT: u64 = 50;

/// When the gate opens the Usurer's patience is gone. The dead come back
/// twice as fast, and this many more slimes wake, in percent of the pack.
pub const SURGE_PERCENT: usize = 50;

/// Once a minute, until the gate opens, a Hoarder wakes: a fat slime that
/// everyone in the room is told about.
#[constant]
pub const HOARDER_TICKS: u32 = 240;

/// It takes three times the hits of a slime, and spills a fragment at
/// every third of them.
#[constant]
pub const HOARDER_HEALTH: u8 = 9;

/// The Hoarder keeps away from where heroes start.
#[constant]
pub const HOARDER_DISTANCE: u8 = 8;

/// Every other slime leaves a fragment behind, of any colour.
#[constant]
pub const FRAGMENT_ONE_IN: u64 = 2;

/// The fragments of one colour a potion takes, and what the Alchemist
/// makes do with.
#[constant]
pub const BREW_FRAGMENTS: u8 = 3;

#[constant]
pub const ALCHEMIST_BREW_FRAGMENTS: u8 = 2;

/// Potions of one kind a hero may drink in one run. Each kind is counted
/// by itself, so a draught of haste never costs anybody their healing.
#[constant]
pub const MAX_POTIONS: u8 = 2;

/// A run of five minutes leaves room for this much healing.
#[constant]
pub const LONG_RUN_HEALS: u8 = 3;

/// The Alchemist drinks this many more of every kind.
#[constant]
pub const ALCHEMIST_MORE_POTIONS: u8 = 1;

/// A potion of healing gives two hearts back.
#[constant]
pub const POTION_HEAL: u16 = 20;

/// A potion of haste makes steps a quarter shorter for six seconds, or
/// until the hero swings.
#[constant]
pub const HASTE_STEP_SLOTS: u64 = STEP_SLOTS * 3 / 4;

#[constant]
pub const HASTE_SLOTS: u64 = 6 * SLOTS_PER_SECOND;

/// A potion of strength doubles what a swing does to a monster for ten
/// seconds. It does nothing to another hero.
#[constant]
pub const STRENGTH_SLOTS: u64 = 10 * SLOTS_PER_SECOND;

/// One kill in five gives a hurt hero half a heart back, and then none for
/// the next 25 seconds.
#[constant]
pub const HEART_ONE_IN: u64 = 5;

#[constant]
pub const HEART_HEAL: u16 = 5;

#[constant]
pub const HEART_SLOTS: u64 = 25 * SLOTS_PER_SECOND;

/// The most stalls the Usurer can have on a map.
pub const MAX_STALLS: usize = 4;

/// Health is counted in tenths of a heart.
#[constant]
pub const HEART: u16 = 10;

/// Most heroes have five hearts. See `Hero::health` for the two who differ.
#[constant]
pub const PLAYER_HEALTH: u16 = 5 * HEART;

/// A glaive or a crook reaches this many tiles in a line.
#[constant]
pub const LINE_REACH: u8 = 2;

/// A thrown vial breaks on the first thing this far away in a line: never
/// on what stands next to the thrower.
#[constant]
pub const THROW_NEAR: u8 = 2;
#[constant]
pub const THROW_FAR: u8 = 4;

/// What a blow does to a monster that never saw it coming, and under a
/// potion of strength. The two do not add up.
#[constant]
pub const HEAVY_BLOW: u8 = 2;

/// How far a mallet throws a monster back. Any other blow throws it one tile.
#[constant]
pub const MALLET_PUSH: u8 = 2;

/// How many hits a Gilded Slime takes.
#[constant]
pub const SLIME_HEALTH: u8 = 3;

/// A slime's pounce costs one heart.
#[constant]
pub const SLIME_HIT: u16 = 10;

/// A slime notices players this many steps away.
#[constant]
pub const SLIME_SIGHT: u8 = 4;

/// How far a slime pounces, in tiles.
#[constant]
pub const SLIME_REACH: u8 = 2;

/// The warning before a pounce lands: half a second to step out of its way.
#[constant]
pub const SLIME_WINDUP_TICKS: u8 = 2;

/// A hero who goes down alone has every slime to themselves, and gets a
/// quarter of a second more to step out of a pounce.
#[constant]
pub const SOLO_WINDUP_TICKS: u8 = 3;

/// A slime with nobody in sight takes a step every two seconds, any way the
/// dice say.
#[constant]
pub const ROAM_TICKS: u32 = 8;

/// It strays no further than this from where it rose, so the lairs of a
/// map still say where its slimes are.
#[constant]
pub const ROAM_LEASH: u8 = 2;

/// Of the slimes a map has room for, one in this many is a Pinchbat and
/// another one a Safeback.
pub const PACK_SHARE: usize = 7;

/// How many hits a Pinchbat takes.
#[constant]
pub const PINCHBAT_HEALTH: u8 = 2;

/// A Pinchbat notices players this many steps away.
#[constant]
pub const PINCHBAT_SIGHT: u8 = 6;

/// It flies a tile every tick, four a second: no hero outruns it for long.
#[constant]
pub const PINCHBAT_STEP_TICKS: u32 = 1;

/// With a hero's coins in its claws it is heavy, and only makes two tiles
/// a second. A hero who runs after it catches it.
#[constant]
pub const LADEN_STEP_TICKS: u32 = 2;

/// After a swoop that missed it takes two seconds before it swoops again.
#[constant]
pub const PINCHBAT_REST_TICKS: u8 = 8;

/// A Pinchbat's swoop takes this share of the HELLER a hero carries. It is
/// small enough that one theft alone never puts a debt over the red line
/// that was not close to it.
#[constant]
pub const PINCH_PERCENT: u64 = 8;

/// How many hits a Safeback takes, none of them from the front.
#[constant]
pub const SAFEBACK_HEALTH: u8 = 4;

/// A Safeback notices players this many steps away.
#[constant]
pub const SAFEBACK_SIGHT: u8 = 5;

/// It crawls one tile a second.
#[constant]
pub const SAFEBACK_STEP_TICKS: u32 = 4;

/// The warning before its slam: three quarters of a second to get out
/// from beside it, or behind it.
#[constant]
pub const SAFEBACK_WINDUP_TICKS: u8 = 3;

/// After a slam it sits for a second and a half without turning.
#[constant]
pub const SAFEBACK_REST_TICKS: u8 = 6;

/// A Safeback's slam costs a heart and a half.
#[constant]
pub const SAFEBACK_HIT: u16 = 15;

/// One hit does for an imp. Another is sent once it has rested.
#[constant]
pub const IMP_HEALTH: u8 = 1;

/// An imp knows where those who owe are, from one end of the largest
/// map to the other. It has no eyes for anybody else.
#[constant]
pub const IMP_SIGHT: u8 = 200;

/// It runs a tile every tick, four a second: a hero who runs gets away
/// from it, but not by much.
#[constant]
pub const IMP_STEP_TICKS: u32 = 1;

/// The warning before it reaches for the purse of whoever stands in front
/// of it.
#[constant]
pub const IMP_WINDUP_TICKS: u8 = 2;

/// After that it stands where it is for a second, hit or miss, before it
/// comes on again.
#[constant]
pub const IMP_REST_TICKS: u8 = 4;

/// An imp's blow takes this share of the HELLER a debtor carries as a
/// collection fee, and no health. It pays nothing off the debt.
#[constant]
pub const COLLECTION_FEE_PERCENT: u64 = 2;

/// Alone there is nobody else for it to go after, and no rival to fear.
#[constant]
pub const SOLO_COLLECTION_FEE_PERCENT: u64 = 3;

/// This share of the collection fees is burned. The rest is the vault's.
#[constant]
pub const COLLECTION_FEE_BURN_PERCENT: u64 = 10;

/// The master of a dungeon, the Mintmaster under the Old Mint, the Alpha in
/// Blackwood and the Dragon on his hoard, wakes once in a run, after the
/// gate has opened: the dice pick the moment as it opens, within this share
/// of the time it stays open. The Usurer lends nothing by then, so no loan can be timed to him.
/// It is a short while, so that whoever owes always has time to fight him
/// before their debt first doubles.
#[constant]
pub const MASTER_WITHIN_PERCENT: u32 = 10;

/// He is heard for five seconds before he gets up.
#[constant]
pub const MASTER_WARNING_TICKS: u32 = 20;

/// And he is not heard for the first ten seconds after the gate has
/// opened: the dice never pick a moment sooner. The gate, the Usurer's imp
/// and the master each get their own moment that way.
#[constant]
pub const MASTER_QUIET_TICKS: u32 = 40;

/// The imp is sent this long after the gate has opened, five seconds.
#[constant]
pub const IMP_AFTER_GATE_TICKS: u32 = 20;

/// He notices players this many steps away, and goes back to his press when
/// nobody is.
#[constant]
pub const MINTMASTER_SIGHT: u8 = 6;

/// He walks two tiles a second.
#[constant]
pub const MINTMASTER_STEP_TICKS: u32 = 2;

/// The warning before his hammer comes down: three quarters of a second to
/// get out of its reach.
#[constant]
pub const MINTMASTER_WINDUP_TICKS: u8 = 3;

/// Then he needs a second and a half to lift it again and does not move.
/// That is the moment to go in.
#[constant]
pub const MINTMASTER_REST_TICKS: u8 = 6;

/// The floor throws everyone within this many steps of him, walls or not.
#[constant]
pub const MINTMASTER_REACH: u8 = 2;

/// It costs them a heart and a half.
#[constant]
pub const MINTMASTER_HIT: u16 = 15;

/// Every hit he takes knocks dust off him: for each one this share of what
/// a slime leaves at the start of a run. So his hoard is split by who did
/// the work, and the blow that fells him pays like a slime on top.
#[constant]
pub const MASTER_DUST_PERCENT: u64 = 25;

/// At every third of his health he strikes gold blanks that come alive: up
/// to this many dead slimes of the pack wake two steps from him. The Alpha
/// howls, and as many dead Werewolves come.
pub const MASTER_BLANKS: usize = 2;

/// A bot sits in every seat a lobby closed with nobody in, and is nearly a
/// match for a hero: it takes seven blows, one fewer than a hero with five
/// hearts takes from another, and notices one from eight steps off, which
/// is about as far as a hero sees it from.
#[constant]
pub const BOT_HEALTH: u8 = 7;

#[constant]
pub const BOT_SIGHT: u8 = 8;

/// It walks four tiles a second, a step short of what a hero runs.
#[constant]
pub const BOT_STEP_TICKS: u32 = 1;

/// It strikes the tile in front of it for half a heart, a little less
/// than a hero takes off another, and a blow it takes does not stop it.
#[constant]
pub const BOT_HIT: u16 = HEART / 2;

/// It draws back for a quarter of a second before it strikes. After, it
/// stands a moment where a hero can hit back, takes a step away from
/// whoever it struck and comes in again, which makes four blows in five
/// seconds.
#[constant]
pub const BOT_WINDUP_TICKS: u8 = 1;

#[constant]
pub const BOT_REST_TICKS: u8 = 3;

/// With nobody in sight it wanders a step every half second, and a good
/// way from the seat it started in.
#[constant]
pub const BOT_ROAM_TICKS: u32 = 2;

#[constant]
pub const BOT_LEASH: u8 = 12;

/// One bounty is this share of the room's purse, and all of them on one
/// head together are never more than the second: the best hero of a room
/// is not hunted by all of it.
#[constant]
pub const BOUNTY_PERCENT: u64 = 10;

#[constant]
pub const BOUNTY_CAP_PERCENT: u64 = 50;

/// A Werewolf takes as many hits as a slime and notices a hero from a step
/// further off.
#[constant]
pub const WEREWOLF_HEALTH: u8 = 3;

#[constant]
pub const WEREWOLF_SIGHT: u8 = 5;

/// It runs four tiles a second. A hero is only just faster.
#[constant]
pub const WEREWOLF_STEP_TICKS: u32 = 1;

/// It charges this far in a straight line and costs the first hero in its
/// way a heart.
#[constant]
pub const WEREWOLF_REACH: u8 = 4;

#[constant]
pub const WEREWOLF_HIT: u16 = 10;

/// The warning before it charges is three quarters of a second, and it
/// stands for half a second after.
#[constant]
pub const WEREWOLF_WINDUP_TICKS: u8 = 3;

#[constant]
pub const WEREWOLF_REST_TICKS: u8 = 2;

/// Over Blackwood the moon is up for thirty seconds of a run. The
/// Werewolves go mad under it: half a second of warning and a quarter of
/// rest. The Alpha, if he is awake, gives the same short warning.
#[constant]
pub const MOON_TICKS: u32 = 120;

#[constant]
pub const ENRAGED_WINDUP_TICKS: u8 = 2;

#[constant]
pub const ENRAGED_REST_TICKS: u8 = 1;

/// A Thornling is slow and takes two hits. It spits a thorn down a line of
/// this many tiles, over anything but a wall, half a second after it has
/// taken aim, and the thorn costs half a heart.
#[constant]
pub const THORNLING_HEALTH: u8 = 2;

#[constant]
pub const THORNLING_SIGHT: u8 = 6;

#[constant]
pub const THORNLING_STEP_TICKS: u32 = 2;

#[constant]
pub const THORNLING_REACH: u8 = 5;

#[constant]
pub const THORNLING_REST_TICKS: u8 = 2;

#[constant]
pub const THORN_HIT: u16 = 5;

/// A Will-o'-wisp steals as a Pinchbat does, and no hero outruns it: it is
/// gone and there beside them. One hit puts it out. After it has appeared
/// it hangs there for half a second before it reaches for the purse, and
/// after the grab it does nothing for two seconds.
#[constant]
pub const WISP_HEALTH: u8 = 1;

#[constant]
pub const WISP_SIGHT: u8 = 6;

#[constant]
pub const WISP_BLINK_TICKS: u8 = 2;

#[constant]
pub const WISP_REST_TICKS: u8 = 8;

/// The Alpha notices a hero from far off and charges further than his
/// pack. The blow costs a heart and a half, and he stands for a second
/// after it, moon or not: the moment to go in.
#[constant]
pub const ALPHA_SIGHT: u8 = 8;

#[constant]
pub const ALPHA_STEP_TICKS: u32 = 2;

#[constant]
pub const ALPHA_REACH: u8 = 6;

#[constant]
pub const ALPHA_HIT: u16 = 15;

#[constant]
pub const ALPHA_REST_TICKS: u8 = 4;

/// What a tick in molten gold or lava costs a hero, in tenths of a heart:
/// most of a heart for every second they stay in it.
#[constant]
pub const SCALD_HIT: u16 = 2;

/// A Hoard Wyrmling is as quick as a wolf and takes two hits. Half a second
/// after it has taken aim it breathes fire down a line of three tiles, which
/// costs every hero in it half a heart. Then it is out of breath for a
/// second: the moment to hit back.
#[constant]
pub const WYRMLING_HEALTH: u8 = 2;

#[constant]
pub const WYRMLING_SIGHT: u8 = 5;

#[constant]
pub const WYRMLING_STEP_TICKS: u32 = 1;

#[constant]
pub const WYRMLING_REACH: u8 = 3;

#[constant]
pub const WYRMLING_HIT: u16 = 5;

#[constant]
pub const WYRMLING_REST_TICKS: u8 = 4;

/// A Gold Golem is slow and takes four hits. Its fists break the floor in a
/// cross, two tiles out each way, three quarters of a second after it has
/// raised them. That costs a heart and a half, and it stands for as long
/// again afterwards.
#[constant]
pub const GOLEM_HEALTH: u8 = 4;

#[constant]
pub const GOLEM_SIGHT: u8 = 5;

#[constant]
pub const GOLEM_STEP_TICKS: u32 = 2;

#[constant]
pub const GOLEM_REACH: u8 = 2;

#[constant]
pub const GOLEM_HIT: u16 = 15;

#[constant]
pub const GOLEM_WINDUP_TICKS: u8 = 3;

#[constant]
pub const GOLEM_REST_TICKS: u8 = 3;

/// An Armoured Imp steals as a Pinchbat does, from five tiles off: it
/// throws a hook down a line at the first hero in the way. It takes three
/// hits, and after a throw it does nothing for two seconds.
#[constant]
pub const ARMOURED_HEALTH: u8 = 3;

#[constant]
pub const ARMOURED_SIGHT: u8 = 6;

#[constant]
pub const HOOK_REACH: u8 = 5;

#[constant]
pub const ARMOURED_REST_TICKS: u8 = 8;

/// The Dragon never leaves his gold, and he is three tiles wide and three
/// deep on it. He notices a hero from far off. A second after he has drawn
/// breath his fire fills three lines side by side, six tiles long from
/// where his body ends, and costs every hero in them a heart and a half.
/// Then he rests for three quarters of a second: the moment to go in.
#[constant]
pub const DRAGON_SIGHT: u8 = 8;

/// Counted from the middle of him.
#[constant]
pub const DRAGON_REACH: u8 = 7;

#[constant]
pub const DRAGON_HIT: u16 = 15;

#[constant]
pub const DRAGON_WINDUP_TICKS: u8 = 4;

#[constant]
pub const DRAGON_REST_TICKS: u8 = 3;

/// A slime hops one tile every other tick: two tiles a second, so a hero
/// who runs gets away from it.
#[constant]
pub const SLIME_STEP_TICKS: u32 = 2;

/// After a pounce it sits still for a second, hit or miss. That is the
/// moment to strike back.
#[constant]
pub const SLIME_REST_TICKS: u8 = 4;

/// A dead slime leaves gilded dust. At par, the dust of one slime is worth
/// this share of its killer's stake: their purse and whatever they have
/// borrowed.
#[constant]
pub const SLIME_DROP_PERCENT: u64 = 8;

/// The Merchant's price for no good ever leaves these bounds, in
/// hundredths of a percent of par. Plate swings between them. A run's
/// escrow is filled for the ceiling.
#[constant]
pub const PRICE_FLOOR_BPS: u64 = 6_000;

#[constant]
pub const PRICE_CEILING_BPS: u64 = 12_500;

/// Dust is the steady one: its price keeps to a narrow band around the
/// same middle.
#[constant]
pub const DUST_FLOOR_BPS: u64 = 8_500;

#[constant]
pub const DUST_CEILING_BPS: u64 = 10_000;

/// Feathers lie between the two.
#[constant]
pub const FEATHER_FLOOR_BPS: u64 = 7_000;

#[constant]
pub const FEATHER_CEILING_BPS: u64 = 11_500;

/// In every run one good is in demand: whoever leaves it leaves this much
/// more of it, in percent.
#[constant]
pub const TILT_PERCENT: u64 = 25;

/// Every ten seconds the price is headed somewhere new.
#[constant]
pub const TIDE_TICKS: u32 = 40;

/// A good worth a whole purse at par, sold at once, presses its price down by
/// a quarter.
#[constant]
pub const SALE_PRESSURE_BPS: u64 = 2_500;

/// There are few buyers for feathers: the same sale presses their price
/// down twice as far.
#[constant]
pub const FEATHER_PRESSURE_BPS: u64 = 5_000;

/// Sales never press it down by more than this.
#[constant]
pub const MAX_PRESSURE_BPS: u64 = 4_000;

/// The pressure eases off by half a percent of par every second.
#[constant]
pub const PRESSURE_EASE_BPS: u64 = 12;

/// The Merchant's fee on every sale. It stays in the vault.
#[constant]
pub const MERCHANT_FEE_PERCENT: u64 = 5;

/// What the Merchant pays for the iron of an arm with nothing left in it.
#[constant]
pub const SCRAP_PRICE: u64 = 2 * HELLER;

/// What is still in the pouch at the gate goes to the Tollkeeper, who pays
/// this share of the Merchant's price.
#[constant]
pub const GATE_SALE_PERCENT: u64 = 80;

/// The Usurer lends up to this many purses, once per run.
#[constant]
pub const LOAN_PURSES: u64 = 2;

/// His fee, kept back from the loan as he hands it over.
#[constant]
pub const LOAN_FEE_PERCENT: u64 = 5;

/// Of that fee, this share is burned. The rest goes to the vault.
#[constant]
pub const LOAN_FEE_BURN_PERCENT: u64 = 50;

/// Until the gate opens, a debt grows by 0.2% of the loan every second,
/// counted in hundredths of a percent.
#[constant]
pub const INTEREST_BPS_PER_SECOND: u64 = 20;

/// When the gate opens the Usurer calls his loans in: from then on a debt
/// doubles every time this share of the run has passed.
#[constant]
pub const CALL_IN_PERCENT: u64 = 30;

/// The red line: when a debt reaches this share of what the hero carries,
/// the Usurer takes it out of that at once and comes for them in person.
/// It is also the most he takes, so a debtor always keeps the rest.
#[constant]
pub const LIQUIDATION_PERCENT: u64 = 85;

/// How long he gloats at his stall before he sets off: two seconds.
#[constant]
pub const USURER_WARNING_TICKS: u8 = 8;

/// He takes a step every tick, four a second, and walls do not stop him.
/// A hero who keeps running stays ahead of him.
#[constant]
pub const USURER_STEP_TICKS: u8 = 1;

/// He is after a hero for fifteen seconds. Whoever he has not reached by
/// then stays in the run.
#[constant]
pub const COLLECTION_TICKS: u8 = 60;

/// Whoever he is after can throw coins in his way. A throw costs this share
/// of the HELLER they carry, and never less than one coin.
#[constant]
pub const THROW_PERCENT: u64 = 5;

/// He stops for a second to pick them up.
#[constant]
pub const THROW_HOLD_TICKS: u8 = 4;

/// It works this many times in one chase.
#[constant]
pub const MAX_THROWS: u8 = 3;

/// The toll at the gate, as a share of the purse: what it starts at when the
/// gate opens and what it has fallen to when time is up. After that it
/// climbs again, second by second, to the late fee: waiting for the hounds
/// never pays.
#[constant]
pub const TOLL_START_PERCENT: u64 = 160;

#[constant]
pub const TOLL_END_PERCENT: u64 = 10;

#[constant]
pub const LATE_TOLL_PERCENT: u64 = 60;

/// The toll takes at most this share of what a hero made below, so that
/// whoever made something and walks out takes some of it home.
#[constant]
pub const TOLL_CAP_PERCENT: u64 = 80;

/// A hero alone down there pays this share of the toll: nobody is left
/// behind for them to out-wait, and a fair run should come out ahead.
#[constant]
pub const SOLO_TOLL_PERCENT: u64 = 20;

/// Of a toll, this share is burned. The rest goes to the vault.
#[constant]
pub const TOLL_BURN_PERCENT: u64 = 5;

/// A hero who falls, or is still inside when the run ends, keeps at most this
/// share of the purse and nothing they won.
#[constant]
pub const KEPT_ON_DEATH_PERCENT: u64 = 80;

/// Of what a fallen hero loses, this share is burned. The rest goes to the vault.
#[constant]
pub const DEATH_BURN_PERCENT: u64 = 10;

/// A hero's blow costs another hero seven tenths of a heart, so it takes
/// eight to fell one who is unhurt.
#[constant]
pub const PLAYER_HIT: u16 = 7;

/// Of what a hero loses to another hero's blade, this share goes to whoever
/// struck them down.
#[constant]
pub const KILLER_PERCENT: u64 = 80;

/// And this share is burned. The rest goes to the vault.
#[constant]
pub const KILL_BURN_PERCENT: u64 = 5;

/// Every hero has one ability besides their weapon. It takes the time of a
/// swing and is ready again after its own rest: these seconds for the
/// shorter ones, Garrick's, Oswin's and Brannoc's.
#[constant]
pub const ABILITY_SECONDS: u64 = 4;

/// Sylvae's snare takes a little longer.
#[constant]
pub const SNARE_SECONDS: u64 = 5;

/// And those that get a hero out of trouble the longest: Wren's dash,
/// Kestrel's shadow step, Pell's pipes and Mags's false purse.
#[constant]
pub const ESCAPE_SECONDS: u64 = 6;

/// A blow from another hero or from a bot leaves a hero reeling for half a
/// second: they can walk, but not swing. For a second and a half after
/// that the next blow only hurts, so nobody is held down.
#[constant]
pub const REEL_TICKS: u32 = 2;

#[constant]
pub const REEL_SPARED_TICKS: u32 = 6;

/// Behind Garrick's shield and in Wren's dash no monster's blow lands for
/// half a second. Garrick's shield stops another hero's blow as well.
#[constant]
pub const GUARD_TICKS: u32 = 2;

/// Garrick's shield throws a monster back this far.
pub const BASH_PUSH: u8 = 2;

/// Wren dashes this many tiles at once, and so does Kestrel when she has
/// no monster to step behind.
#[constant]
pub const DASH_TILES: u8 = 2;

/// Oswin's frost bomb flies this far at most and bursts over the tiles
/// around where it lands. What lives through it is slow for a second.
#[constant]
pub const FROST_FAR: u8 = 4;

#[constant]
pub const FROST_TICKS: u8 = 4;

/// Brannoc's crack runs through this many tiles ahead of him.
#[constant]
pub const CRACK_REACH: u8 = 3;

/// Sylvae's vines take hold of the first monster this near in a line, and
/// hold it for a second and a half.
#[constant]
pub const SNARE_REACH: u8 = 3;

#[constant]
pub const SNARE_TICKS: u8 = 6;

/// Kestrel steps behind the nearest monster within this many steps, if she
/// could walk around it in no more than the second number: enough for one
/// that looks straight at her from as far off as she can see it.
#[constant]
pub const SHADOW_SIGHT: u8 = 3;

pub const SHADOW_STEPS: u8 = 6;

/// Pell's pipes send every monster within this many steps running for a
/// second.
#[constant]
pub const PANIC_REACH: u8 = 2;

#[constant]
pub const PANIC_TICKS: u8 = 4;

/// Mags throws her false purse up to this many tiles. For two seconds the
/// monsters that near to it go for it and not for a hero.
#[constant]
pub const PURSE_FAR: u8 = 3;

#[constant]
pub const PURSE_TICKS: u32 = 8;

#[constant]
pub const PURSE_SIGHT: u8 = 4;

/// What each debtor owes the Usurer on the contract they came to him with,
/// in the order of `Hero`. Placeholders until the economy is simulated.
#[constant]
pub const HERO_DEBTS: [u64; 8] = [
    160 * HELLER,
    100 * HELLER,
    150 * HELLER,
    140 * HELLER,
    130 * HELLER,
    110 * HELLER,
    120 * HELLER,
    100 * HELLER,
];

/// The Usurer's cut of what a run paid a debtor above the purse it cost
/// them. It goes to the vault and counts toward their contract.
#[constant]
pub const CUT_PERCENT: u64 = 10;

/// What every pawn ticket is called for short, where wallets read its
/// picture from, which stays empty until the game has a host.
pub const TICKET_SYMBOL: &str = "PAWN";
pub const TICKET_URI: &str = "";

/// What the Merchant's wares cost, as shares of the room's purse in the
/// order of `Ware`, so that no purse is priced out, and how many of each a
/// hero carries at a time. A writ or a token is never used up in their
/// hands, so for those it is how many a run.
#[constant]
pub const WARE_PERCENT: [u64; 4] = [15, 20, 40, 15];
#[constant]
pub const WARE_CARRY: [u8; 4] = [2, 2, 1, 1];

/// A fire flask flies this many tiles, takes this much off the first
/// monster in its way and a plain blow off every other one around it.
#[constant]
pub const FLASK_FAR: u8 = 5;
#[constant]
pub const FLASK_POWER: u8 = 3;

/// For this many ticks after a shade draught no monster notices the hero.
#[constant]
pub const SHADE_TICKS: u32 = 10;

/// What the Tollkeeper's Token takes off the toll, in percent.
#[constant]
pub const TOKEN_PERCENT: u64 = 20;

/// A pawn ticket's mint: `[TICKET_SEED, gear, run, wallet]`. Its address
/// is made of the find, so a find has one ticket and never a second. What
/// makes a token a ticket in a later run is its stub, below.
#[constant]
pub const TICKET_SEED: &[u8] = b"ticket";

/// What is left in an arm: `[CHARGES_SEED, mint]`.
#[constant]
pub const CHARGES_SEED: &[u8] = b"charges";

/// A crossbow has this many bolts in all, and a hero takes this many into
/// a run. A bolt flies this far and takes half a heart off a hero.
#[constant]
pub const CROSSBOW_CHARGES: u16 = 15;
#[constant]
pub const CROSSBOW_A_RUN: u8 = 5;
#[constant]
pub const BOLT_FAR: u8 = 5;
#[constant]
pub const BOLT_HIT: u16 = HEART / 2;

/// A pike the same, in thrusts. It reaches this far and throws a monster
/// back this many tiles.
#[constant]
pub const PIKE_CHARGES: u16 = 18;
#[constant]
pub const PIKE_A_RUN: u8 = 6;
#[constant]
pub const PIKE_FAR: u8 = 2;
#[constant]
pub const PIKE_PUSH: u8 = 2;

/// The Usurer's Lash, in cracks. It reaches this far, drags a monster a
/// tile closer and knocks this much loot out of it, and takes this off a
/// hero. Every crack adds its price to what the hero owes.
#[constant]
pub const LASH_CHARGES: u16 = 24;
#[constant]
pub const LASH_A_RUN: u8 = 8;
#[constant]
pub const LASH_FAR: u8 = 3;
#[constant]
pub const LASH_HIT: u16 = HEART / 2;
#[constant]
pub const LASH_DUST: u64 = HELLER;
#[constant]
pub const LASH_PRICE: u64 = HELLER;

/// The Brimstone Blade, in blows of the hero's own weapon that land. Each
/// takes this much more off a monster and this much more off a hero, and
/// adds its price to what the hero owes.
#[constant]
pub const BLADE_CHARGES: u16 = 18;
#[constant]
pub const BLADE_A_RUN: u8 = 6;
#[constant]
pub const BLADE_POWER: u8 = 1;
#[constant]
pub const BLADE_HIT: u16 = HEART / 2;
#[constant]
pub const BLADE_PRICE: u64 = 2 * HELLER;

/// The Mintmaster's Hammer, in slams. A slam takes this off every hero
/// around and holds every monster around for this many ticks. Whoever has
/// it in hand walks this much slower, in percent, while a slam is left.
#[constant]
pub const HAMMER_CHARGES: u16 = 5;
#[constant]
pub const HAMMER_A_RUN: u8 = 5;
#[constant]
pub const SLAM_HIT: u16 = HEART / 2;
#[constant]
pub const SLAM_TICKS: u8 = 2;
#[constant]
pub const HAMMER_SLOW_PERCENT: u64 = 25;

/// In this many runs of a hundred, the Alpha and the Dragon leave their
/// arm and not their trophy.
#[constant]
pub const MASTER_ARM_PERCENT: u64 = 50;

/// The stub the Usurer keeps of a pawn ticket: `[STUB_SEED, mint]`.
#[constant]
pub const STUB_SEED: &[u8] = b"stub";

/// A ticket is worn by one hero at a time, until their run is paid out. A
/// run that never comes home must not hold it for good, so after about a
/// day of Solana's slots it can be worn again whatever became of that run.
#[constant]
pub const STUB_HOLD_SLOTS: u64 = 216_000;

/// A ticket offered on the Pawn Exchange: `[LISTING_SEED, mint, seller]`.
#[constant]
pub const LISTING_SEED: &[u8] = b"listing";

/// The Pawn Exchange's record of its last sales: `[EXCHANGE_SEED]`.
#[constant]
pub const EXCHANGE_SEED: &[u8] = b"exchange";

/// What a wallet calls itself, and the claim on a name.
pub const PROFILE_SEED: &[u8] = b"profile";
pub const NAME_SEED: &[u8] = b"name";

/// How short and how long a name may be, in letters.
#[constant]
pub const NAME_MIN: u8 = 3;

#[constant]
pub const NAME_MAX: u8 = 16;

/// A name is kept for about a day of Solana's slots before it can be
/// changed again, so nobody sheds a bad one between two runs.
#[constant]
pub const RENAME_SLOTS: u64 = 216_000;

/// The exchange fee: this much of the price a buyer pays is burned, in
/// percent, and the seller gets the rest.
#[constant]
pub const EXCHANGE_FEE_PERCENT: u64 = 5;

/// How many sales the Pawn Exchange remembers.
pub const SALES_KEPT: usize = 16;

/// In this many runs of a hundred, a chest holds something to wear.
#[constant]
pub const FIND_PERCENT: u64 = 65;

/// The Ring of Greed makes kills leave this much more, in percent, and
/// monsters notice its wearer from this many tiles further away. The
/// Muffled Purse hides its wearer for as many tiles.
#[constant]
pub const RING_PERCENT: u64 = 25;
#[constant]
pub const GLOW_TILES: i8 = 2;
