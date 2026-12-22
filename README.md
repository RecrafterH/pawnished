# Pawnished

![The debtors and the Usurer](docs/key_art.png)

**Borrow. Trade. Get liquidated.** A top-down pixel dungeon where the market
is the game: you borrow from a demon, sell loot at a price every player
moves, and race for a gate whose toll falls while you wait.

Built for Solana Blitz v11, theme "Play the Market: Entertainment Finance".
Every move, blow, loan and sale is a transaction on a MagicBlock ephemeral
rollup; stakes, payouts and pawn tickets live on Solana.

- Play it: <https://pawnished.vercel.app>
- Watch it (80 seconds): <https://youtu.be/g0uiz2XxwdA>
- Program on devnet: `JDTnMen4dBid2xR6TCtTKxZYChnnQoGdXan3toMG7SUN`
- Every rule and number, with worked examples: [DESIGN.md](DESIGN.md)
- No wallet, no SOL and no sign-up needed to play. Signing in with an
  e-mail address is optional, and keeps your wallet across browsers. What
  a guest holds by then, HELLER and pawn tickets, moves to that wallet.

## The game in a minute

The goal: come back up with more HELLER than you took down.

You play a debtor. Every run goes like this:

1. **Stake.** Put a purse of HELLER into the run and go down into a
   dungeon. HELLER is the game's token and is free on devnet.
2. **Borrow, if you dare.** The Usurer lends on the spot. With borrowed
   coin every kill pays more, but the debt grows every second.
3. **Fight.** Kill monsters. They drop goods: gold dust, plate and
   feathers.
4. **Sell.** The Merchant buys your goods at a price that moves: every
   sale pushes it down for everyone in the room.
5. **Get out.** Partway through, the gate opens and the loans are called
   in. Leaving costs a toll, and the toll falls the longer you wait. Pay
   the toll and your debt, and the rest goes to your wallet on Solana.

Three things can go wrong:

- **You get liquidated.** When your debt reaches 85% of what you carry,
  the red line on your bar, the Usurer takes the debt out of what you
  carry, never more than that 85%, and comes for you in person.
- **You fall.** Then you keep at most 80% of the purse you came with.
- **You stay too long.** When time is up his hounds are let loose, the
  toll climbs again, and the gate shuts on whoever is left.

You play alone, in a duel, or in a room of four or eight.

![Opening a chest in the Old Mint, with the debt running](docs/gameplay.png)

### The rules in more detail

Everyone down here owes the Usurer. You pick one of eight debtors, put a
purse of HELLER into the room's escrow and go down. Each debtor still
owes the Usurer on a contract of their own. A tenth of any profit you
bring home goes toward it, and a debtor whose contract is paid off is
redeemed.

1. **Loot.** Monsters leave three goods: common ones leave gold dust,
   armoured ones leave plate, and flying ones leave feathers. The
   Merchant buys each at a price of its own. Dust is steady, plate swings
   wide, and feathers find few buyers. A price drifts where a random draw sends it, and every sale
   of a good presses its price down for everyone in the room. Each run
   is after one of the three and gets a quarter more of it. Which one
   changes every quarter of an hour, and the price board in the square
   says it before anyone goes down.
2. **Borrow.** The Usurer's stalls lend on the spot. Borrowed coin makes
   every kill pay more. Interest runs until the gate opens; then the
   loans are called in, and a debt doubles at every call until time is
   up.
3. **Get out.** The gate's toll starts high and falls. Leave early and
   keep less, or wait and risk the rest: bots, imps and thieves come right
   up to the gate. The toll never takes more than 80% of what you made
   below, so whoever made something takes some of it home, and the purse
   you came down with is not the Tollkeeper's to take. When time is up the
   Usurer lets his hounds loose in three packs, and the last pack cannot
   be killed. The toll climbs again until the gate shuts on whoever is
   left.
4. **Or get liquidated.** The red line on your bar is 85% of what you
   carry. When the debt reaches it, the Usurer takes the debt out of what
   you carry, never more than that 85%, and comes for you in person. You
   can throw coins in his way.

Fall, and you keep at most 80% of your purse. Walk out, and what you carry
is yours, less the Usurer's cut toward your debtor's contract. Pay a
contract off and that debtor is redeemed.

**Rooms:** alone, a duel, a squad of four or a room of eight, in three
dungeons (the Old Mint, Blackwood, the Dragon's Hoard). In rooms with
other players a hero can be struck down for most of what they carry, and
in a room of four or eight anyone may put a bounty on another head. Seats
nobody takes are filled by bots, marked BOT, so a room is never empty.

**Pawn tickets:** what a hero carries out of a boss fight or a chest is
written out as a token of its own, with where it was found, by whom and in
which run. Some are worn in later runs. All of them can be offered on the
Pawn Exchange for HELLER.

**Arms:** some tickets are arms with charges that are kept on chain: a
crossbow, a pike, the Usurer's Lash, the Brimstone Blade and the
Mintmaster's Hammer. A hero takes one into a run beside their own weapon.
Every crack of the lash and every blow of the blade adds to what the hero
owes, and the hammer slows whoever carries it. An arm is sold on the
Exchange with exactly what is left in it, and a listed ticket stays out of
its seller's runs: the program checks both. One with nothing left in it is
not sold. It is a keepsake, or the Merchant pays 2 HELLER for the iron and
the ticket is burned.

**The town shop:** between runs the Merchant sells potions and wares for
HELLER into a bag the chain keeps for each wallet. A hero takes down what
they may carry. What comes back up unused goes into the bag again, and
whoever falls loses what they brought.

**Standings:** each wallet has a record on chain that only a payout can
write. The Pawn Book ranks wallets by HELLER carried home and by the
largest loan carried out through the gate.

**Names:** a wallet can take a name, which the others in a room and on
the Pawn Exchange read. A name belongs to one wallet at a time, in
whatever case it is written: the claim on it sits at an address made from
the name, and an address can only be taken once. It can be changed once a
day. Until then a wallet goes by a number of its own.

### Keys

|                                       |                |
| ------------------------------------- | -------------- |
| Walk                                  | Arrows or WASD |
| Strike                                | Space or J     |
| Ability                               | C              |
| Borrow at a stall                     | 1 or 2         |
| Open a chest, pay the toll, sell loot | E              |
| Throw coins at the Usurer             | Q              |
| Put a bounty on a rival on screen     | B, twice       |
| Throw a flask, drink shade            | R, V           |
| Use a found arm                       | T              |
| Brew a potion                         | F, G, H        |

On a touch screen four arrows and named buttons take their place.

## How it runs on chain

```
Solana (devnet)                         MagicBlock rollup
---------------                         -----------------
create_run / join_run                   ready_run   asks the oracle for a draw
  purse into the run's escrow           begin_run   its answer places monsters and chests
start_run / delegate_player  ------->   move_player, attack, use_ability, borrow,
                                        sell_loot, open_chest, place_bounty, ...
close_player                 <-------   tick_run    moves the monsters, 4 times a second
  pays out of the escrow                leave_run   pays the toll at the gate
mint_ticket                             settle_run / settle_player
  writes out a pawn ticket
```

- **Ephemeral rollups.** A run's three kinds of account (the run, its
  monsters, each player) are delegated for the length of the run and
  committed back when it ends. A hero steps five times a second, each step
  a transaction.
- **Randomness.** MagicBlock's VRF oracle draws where monsters and chests
  stand and where the Merchant's three prices head. A draw is asked for
  in one transaction and answered in another that only the oracle can
  sign. That makes the demand side random and verifiable. The supply
  side is the players: what they sell moves the price. No price in the
  game follows a real-world market.
  What a kill leaves that has no value outside the run, fragments and
  hearts, is drawn from that randomness and the moment of the kill.
  Nothing worth HELLER is: a block can be nudged by whoever makes it.
- **One signature per run.** Going down names a session key, made by the
  page for that run only. It signs the moves; the wallet signs once. This
  is the game's own key, held in the player account, not MagicBlock's
  Session Keys program.
- **No SOL for players.** A payer service pays the fees for what a player does
  on Solana: the faucet, lobbies, payouts, tickets, the town shop, the
  Exchange, names and errands. It signs for this program only. If it is
  down, a connected wallet pays for itself.
- **A private errand.** Before a run the Usurer hands each player a
  sealed errand: one of nine jobs, such as opening two chests or striking
  the dungeon's master down. It is dealt on MagicBlock's private rollup,
  where only that player can read it, so nobody knows what a rival is
  after. Kept, it pays back what was not burned of the toll, up to a
  tenth of the purse. Left undone, it costs nothing. See
  [The errand is private](#the-errand-is-private) for the proof.
- **A crank anyone could run.** Everything that must happen without the
  player (monster ticks, ending a run, payouts) is open to any signer by
  the program's rules, so the crank holds no authority and no funds.

### The errand is private

The errand is its own small account. It is taken in the lobby on Solana,
delegated to the private rollup, and there the program closes it to
everyone but the key that plays the hero. The VRF oracle then draws the
job, in a transaction on the same rollup. When the run ends the errand
is opened and committed back to Solana, where the payout reads it and
writes on the wallet's note what it paid. From then on anyone can check
what was asked and whether it was kept.

`app/scripts/errand.ts` proves the sealed part on devnet. It takes an
errand for a new wallet, has it sealed and dealt, and then asks for it as
three parties: its reader, a rival who has signed in to the private
rollup with a key of their own, and someone who has not signed in.

| Asked of the private rollup                              | Reader        | Rival                                 | Not signed in |
| -------------------------------------------------------- | ------------- | ------------------------------------- | ------------- |
| The errand's account                                     | reads the job | nothing                               | nothing       |
| The same among several accounts, or all of the program's |               | nothing                               |               |
| Its transactions by the errand's address                 | finds three   | none                                  |               |
| The same by every other address those transactions name  |               | none                                  |               |
| The blocks those transactions are in                     |               | not in them                           |               |
| One of them by its signature, handed over                | all of it     | no accounts, no instructions, no logs |               |

To repeat it, with a funded devnet key at `keys/sponsor.json`:

```sh
cd app
pnpm payer    # in one terminal
pnpm errand   # in another
```

It prints a line for each row and ends with `private: nothing leaked`,
or with the number of leaks.

What this does not hide: the private rollup runs in a trusted enclave, so
its operator's hardware is trusted. A player's behaviour can give their
errand away. And it stops being a secret when the run ends, by design.

### Money

HELLER has a fixed supply and no mint authority. Monster drops come out of
a vault; tolls, lost purses and uncollected bounties go back to it; part
of every loan fee and the Exchange's 5% fee are burned. A run's escrow
pays out to the player's own wallet only, whoever sends the transaction.
Every number is a constant in the program, and no instruction can change
one. Only an upgrade of the program could, and on devnet its deployer
still holds that key.

On devnet a faucet hands a new wallet its first purse. It stands in for
buying HELLER, which is how players would get it on mainnet.

## Run it yourself

Needs Rust, the Solana CLI 4.1, Anchor 1.2 and pnpm.

```sh
# The program and its tests (in-process, with a local rollup)
anchor run test

# The page, with the payer service and the crank
cd app
pnpm install
pnpm start
```

The project page is then at `http://localhost:5173/`, and the game itself
at `http://localhost:5173/play/`.

`pnpm start` expects a funded devnet key at `keys/sponsor.json` for the
payer service (or `PAYER_KEY`). The page talks to the program deployed on
devnet; to use your own deployment, build with `anchor build`, deploy,
run `pnpm bank` once to set HELLER up, and `pnpm generate` for the client.
Only the house pays for the faucet: put your payer's address in `HOUSE`
in `programs/pawnished/src/constants.rs` before you build.

### Hosting it

The page is static (`pnpm build` writes it to `app/dist`). It calls the
payer service at the address its build is given in `VITE_PAYER`, so that
address has to allow the page's own in its CORS headers. The payer service
and the crank run on a server of their own (`pnpm payer`, `pnpm crank`),
the crank given the payer's address in `PAYER_URL`.

The payer counts what it pays for by visitor, from the last addresses in
`X-Forwarded-For`. Set `PROXIES` to the number of proxies in front of it
that add to that header: with one proxy on the payer's own machine, that
is 1. The proxy must write the caller's address itself rather than keep
what the caller sent, or a visitor can pick their own address.

|                      |                                                       |
| -------------------- | ----------------------------------------------------- |
| `programs/pawnished` | The program (Anchor) and its tests                    |
| `app/src`            | The page: Phaser scenes, the HUD, the chain session   |
| `app/src/generated`  | The program's client, generated from its IDL          |
| `app/server`         | The payer service and the crank                       |
| `app/scripts`        | Setting HELLER up, building the maps into the program |

## Not there yet

Left for after the Blitz, in the order we would build them:

- **Chests dealt at the moment they are opened.** What a chest holds is
  fixed when the run begins today. The oracle that deals the errand
  would deal the find when the lock gives, and on mainnet finds and
  price moves would be dealt on the private rollup, like the errand.
- **A switch for practice rooms.** Bots fill every empty seat today. With
  real stakes they belong in practice rooms only.
- **Bots as players.** Today a bot is a monster with a hero's reach. The
  design for mainnet is a script that plays through the same instructions
  as a person, with its own session key: walking room to room, looting,
  borrowing, leaving through the gate.
- **More to a duel.** Abilities that work on other heroes (a frost that
  slows, vines that hold), a block for everyone, knockback between heroes.
- **Potions and wares on the Pawn Exchange.** What the town shop sells
  sits in the wallet's bag today. Taking it out as tokens, to trade like
  the tickets, is the next step.
- **A price tied to a real market.** One monster whose loot follows the
  live SOL price, read on the rollup from MagicBlock's pricing oracle.
- **Pawning under sealed bids.** A ticket pledged for HELLER and redeemed
  after the run, or sold in the Usurer's back room on MagicBlock's private
  rollup, where nobody sees a bid before the bell.
- **A Bounty Board** in town, and hero and weapon skins at the stall
  beside it.
- **Buyers pay their own rent.** On a sale the payer service covers the
  rent of the buyer's token account, about 0.002 SOL.
- **A mobile app (Solana Seeker).** Today a phone plays the page on its
  side, and added to the home screen it opens without the browser's bars.

### Known limits

- **Tickets.** Pawn tickets are Token-2022 tokens, which not every
  marketplace shows. Tickets written out before stubs existed can be held
  but not worn or listed.
- **What the chain gives away.** Someone reading the chain can see which
  chest opening pays before opening it, and where each price goes about
  ten seconds ahead; in a room with others that could time a chest or a
  sale. It is why the errand, the one thing that has to stay secret,
  lives on the private rollup.
- **Devnet shortcuts.** The faucet hands every new wallet a purse, so one
  person can ask with many wallets, and friends in one room can play into
  each other's hands. Both are for mainnet to close, where HELLER is
  bought and rooms are matched.
- **Listings.** The program takes down a listing whose seller closed the
  ticket's token account by hand, but the page cannot yet.
- **Payouts.** A payout is open to anyone. It has to name the player's
  errand, and while that errand is still on the private rollup it waits
  up to 20 minutes for it. Two gaps are left, each worth at most one
  run's arm charges or one toll refund, never a purse, and both closed
  next by asking for the player's own key. After a run that never began,
  a payout sent by someone else without the arm the player came with
  gives that run's charges back to nobody. And anyone can take an errand
  for another player's seat through the payer service; if they never send
  it on, that player gets no toll refund for the run.
- **Errands left behind.** An errand that nobody ever seals stays on the
  private rollup with its rent.
- **Trust in the rollup.** While a run is played its purses are on the
  rollup, so a rollup that never handed a run back would keep what its
  players brought in.
- **The payer service** gives each visitor an hourly allowance and counts
  on the host in front of it to say who is asking.

## Licence

The code is under the MIT licence, see `LICENSE`. The art, the sound and
the name are not covered by it.
