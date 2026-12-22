# Pawnished: design and economics

Every number in this document is read from the program (`programs/pawnished/src`) and the page (`app/src`) as they stand. Amounts are in HELLER. Worked examples use the 25 HELLER purse, the middle one of the three.

## 1. The game in one paragraph

Pawnished is a top-down pixel dungeon run on Solana and MagicBlock's Ephemeral Rollups. The theme is "Play the Market: Entertainment Finance": you go down with a purse of HELLER, kill monsters for goods, sell those goods at a price that moves, and get out through the gate before the hounds come. The Usurer lends you more and makes every monster pay more, but his debt grows, doubles once the gate opens, and he collects in person if it gets too close to what you carry. Every hero is a debtor with a contract to pay off, and what you carry out of a chest becomes a pawn ticket you can wear or trade.

## 2. The loop of a run

1. **Town (the square).** Pick one of the eight debtors. Buy potions and wares from the Merchant. Wear pawn tickets. Read the prices board and see what good is wanted.
2. **Lobby.** Open or join a room: Alone, Duel, Squad or Full. The host picks the dungeon and the purse (10, 25 or 50). Everyone stakes the same purse. After 30 seconds anyone may start. Bots take the empty seats.
3. **Run.** Kill, loot, open chests, brew potions, sell goods to the Merchant. Borrow from the Usurer before the gate opens if you like.
4. **Gate.** It opens partway through. The toll is highest when it opens and falls until time is up.
5. **Time up and overtime.** The Usurer looses his hounds in three waves. The toll climbs again. Whoever is still inside when overtime ends is treated as fallen.
6. **Settlement.** Everyone is paid out on Solana: escaped, fell, struck down by a rival, or collected by the Usurer.

## 3. Rooms and timing

| Room  | Seats | Run   | Gate opens | Loans called in every | Overtime | Paid kills | Master's hits |
| ----- | ----- | ----- | ---------- | --------------------- | -------- | ---------- | ------------- |
| Alone | 1     | 180 s | 72 s (40%) | 54 s                  | 45 s     | 7          | 12            |
| Duel  | 2     | 180 s | 72 s (40%) | 54 s                  | 45 s     | 7          | 18            |
| Squad | 4     | 300 s | 90 s (30%) | 90 s                  | 60 s     | 17         | 30            |
| Full  | 8     | 300 s | 90 s (30%) | 90 s                  | 60 s     | 24         | 48            |

- A run's clock is the rollup's: 100 slots a second. Heroes take a step every 200 ms (5 tiles a second). Monsters act four times a second.
- Nothing attacks in the first 3 seconds.
- A lobby still open after 10 minutes has been walked away from: anyone may send the purses back. A closed lobby has 60 seconds to begin, or anyone may call it off; then everyone gets their purse back in full.
- **Gate opening.** From then on the dead come back twice as fast, 50% more slimes wake at once, the Usurer lends no more, every loan is called in, and the Usurer's imps are sent 5 seconds later.
- **The master** wakes once in a run, after the gate has opened. He is heard 10 seconds after it opens plus a random delay of up to 10% of the time it stays open, and he gets up 5 seconds after that: at 15 to 25.75 s after the gate opens in short rooms, and 15 to 36 s in long rooms.
- **Hounds.** At time up the hounds come in 3 waves spread over overtime. A wave is 4 hounds plus 2 for every hero still inside, up to 8 places. A hound takes 2 hits, scents a hero anywhere on the map and leaps 3 tiles for 1.5 hearts. It rests 1 second after a leap. From the second wave they run twice as fast. Once the last wave is out, no blow hurts them.
- **Hoarder.** A minute into a run, if the gate is not yet open, a fat slime wakes away from where heroes start, and everyone is told. It takes 9 hits and spills a fragment at every third of them.

## 4. The debtors

Most heroes have 5 hearts. Health is counted in tenths of a heart.

| Hero        | Calling   | Hearts | Weapon (reach)                                                                            | Swing  | Ability (cooldown)                                                                                       | Contract debt |
| ----------- | --------- | ------ | ----------------------------------------------------------------------------------------- | ------ | -------------------------------------------------------------------------------------------------------- | ------------- |
| Sir Garrick | Knight    | 6      | Sword: the tile in front                                                                  | 0.4 s  | Shield bash: throws the monster in front back 2 tiles and stops every blow for 0.5 s, a hero's too (4 s) | 160           |
| Wren        | Thief     | 4      | Dagger: the tile in front                                                                 | 0.32 s | Dash: 2 tiles at once, untouchable by monsters for 0.5 s (6 s)                                           | 100           |
| Oswin       | Alchemist | 5      | Vials: the first thing 2 to 4 tiles away                                                  | 0.72 s | Frost bomb: bursts up to 4 tiles off, slows survivors for 1 s (4 s)                                      | 150           |
| Brannoc     | Dwarf     | 5      | Axe: the front tile and both beside it                                                    | 0.64 s | Ground crack: hits everything in the 3 tiles ahead (4 s)                                                 | 140           |
| Sylvae      | Elf       | 5      | Glaive: 2 tiles in a line                                                                 | 0.52 s | Vine snare: holds the first monster within 3 tiles for 1.5 s (5 s)                                       | 130           |
| Kestrel     | Assassin  | 5      | Twin blades: the tile in front, twice as deep into a monster winding up at something else | 0.4 s  | Shadow step: behind the nearest monster within 3 steps, or a 2-tile dash (6 s)                           | 110           |
| Pell        | Satyr     | 5      | Crook: 2 tiles in a line, half as hard on heroes                                          | 0.4 s  | Panic pipes: every monster within 2 steps runs for 1 s (6 s)                                             | 120           |
| Mags        | Coiner    | 5      | Mallet: the tile in front, throws a monster 2 tiles back                                  | 0.52 s | False purse: thrown up to 3 tiles, draws monsters within 4 tiles for 2 s (6 s)                           | 100           |

- Oswin brews a potion from 2 fragments (others 3) and may drink one more of every kind.
- Using an ability takes the time of a swing.
- A blow that never saw it coming does double; a potion of strength also doubles. The two do not add up.
- A hero's blow costs another hero 0.7 of a heart (Pell 0.35). A hit hero reels for 0.5 s: they can walk but not swing. For 1.5 s after that, the next blow only hurts.

**Contracts.** Each wallet holds one contract per hero, for the debt in the table. The Usurer's cut of each run's profit counts toward it (section 10), and so does anything the wallet repays at his stall in town. A contract that is fully paid is redeemed: he takes no more cut, and the card shows the hero's heirloom back (Garrick's sword, Wren's guild token, Oswin's first flask, Brannoc's deed to the vaults, Sylvae's seed, Kestrel's unsigned contract, Pell's pipes, Mags's coin die).

## 5. Dungeons and monsters

Each dungeon has its own maps per room size, its own pack and its own master. The oracle picks the map, where the monsters and chests are, and the price tides.

| Dungeon            | Pack (by sevenths of the slimes' places)                                             | Master         | Master leaves                                                      |
| ------------------ | ------------------------------------------------------------------------------------ | -------------- | ------------------------------------------------------------------ |
| The Old Mint       | 1/7 Safebacks, 1/7 Pinchbats, the rest Gilded Slimes. Molten gold on the floor       | The Mintmaster | The Mintmaster's Hammer (an arm)                                   |
| Blackwood          | 1/7 Will-o'-wisps, 2/7 Werewolves, the rest Thornlings. The moon rises once for 30 s | The Alpha      | The Alpha's Fang (trophy), or in 50% of runs the Usurer's Lash     |
| The Dragon's Hoard | 3/7 Armoured Imps, 2/7 Gold Golems, the rest Hoard Wyrmlings. Lava on the floor      | The Dragon     | The Dragon's Scale (trophy), or in 50% of runs the Brimstone Blade |

**Monsters**

| Monster           | Hits                   | Sees | Moves                            | Attack                                                                        | Leaves              |
| ----------------- | ---------------------- | ---- | -------------------------------- | ----------------------------------------------------------------------------- | ------------------- |
| Gilded Slime      | 3                      | 4    | 2 tiles/s                        | Pounce 2 tiles, 1 heart, 0.5 s warning (0.75 s alone), rests 1 s              | Dust                |
| Pinchbat          | 2                      | 6    | 4 tiles/s (2 when laden)         | Swoop steals 8% of carried HELLER; rests 2 s after a miss                     | Feathers            |
| Safeback          | 4, none from the front | 5    | 1 tile/s                         | Slam 1.5 hearts, 0.75 s warning, rests 1.5 s                                  | Plate               |
| Werewolf          | 3                      | 5    | 4 tiles/s                        | Charge 4 tiles, 1 heart, 0.75 s warning (0.5 s under the moon)                | Plate               |
| Thornling         | 2                      | 6    | 2 tiles/s                        | Thorn down 5 tiles, 0.5 heart                                                 | Dust                |
| Will-o'-wisp      | 1                      | 6    | Blinks beside the hero           | Steals 8%; rests 2 s                                                          | Feathers            |
| Hoard Wyrmling    | 2                      | 5    | 4 tiles/s                        | Fire 3 tiles, 0.5 heart to every hero in it, rests 1 s                        | Feathers            |
| Gold Golem        | 4                      | 5    | 2 tiles/s                        | Cross 2 tiles each way, 1.5 hearts, 0.75 s warning                            | Dust                |
| Armoured Imp      | 3                      | 6    | 4 tiles/s                        | Hook from 5 tiles, steals 8%; rests 2 s                                       | Plate               |
| Mintmaster        | per room               | 6    | 2 tiles/s                        | Hammer throws everyone within 2 steps, through walls, 1.5 hearts; rests 1.5 s | Dust at every hit   |
| Alpha             | per room               | 8    | 2 tiles/s                        | Charge 6 tiles, 1.5 hearts; rests 1 s                                         | Dust at every hit   |
| Dragon            | per room               | 8    | never leaves his gold, 3×3 tiles | Fire in 3 lines, 6 tiles past his body, 1.5 hearts, 1 s warning               | Dust at every hit   |
| Bot (empty seats) | 7                      | 8    | 4 tiles/s                        | Strikes the tile in front for 0.5 heart, 4 blows in 5 s                       | Pays like a monster |

- A Pinchbat with coins is caught by running after it. A hero can be robbed by only one thief at a time. The coins come back only if the thief is killed while the robbed hero is still inside.
- Molten gold and lava cost 0.2 of a heart every quarter second.
- A dead slime wakes again after 12 s, somewhere else, never within 6 tiles of a hero or the gate.
- Every other slime leaves a fragment (any colour). 3 fragments of one colour brew a potion.
- One kill in five gives a hurt hero half a heart back, and then none for 25 s.
- At every third of his health a master wakes up to 2 dead pack monsters beside him.
- The more the heroes inside have borrowed, the faster the dead come back: up to 50% faster with everyone at the limit.

## 6. HELLER, purses and the faucet

- HELLER is an SPL token with 6 decimals, on Solana devnet.
- **Faucet.** A wallet holding less than 25 may claim, and is filled up to 50. It pays only in transactions the team's payer sponsors. The payer gives every visitor 1,500 instructions and 30 claims an hour.
- **Purses.** 10, 25 or 50, chosen by the host. Everyone in a room stakes the same.
- **Vault and escrow.** When a lobby closes, the vault puts the most the run could ever pay into the run's escrow. That is every kill's dust, every chest and every hit on the master, all sold at the price ceiling of 125%. So no run can promise HELLER that another run has already paid out. Whatever nobody takes home goes back to the vault when the last player is paid.

## 7. Loot: what a kill pays

All loot is goods (dust, plate, feathers). It is not HELLER until it is sold.

- **Stake.** Your purse plus whatever you borrowed.
- **One slime's drop.** 8% of the stake, counted at par: 2.0 with a bare 25 purse, 6.0 with the full 50 loan.
- **The pool.** A run's pool is the paid-kill count times the drop of a hero borrowed to the limit. At 25: 42 for Alone and Duel, 102 for Squad, 144 for Full. Every kill takes `your drop × pool left ÷ whole pool`, so a dungeon slowly runs dry. Monsters still respawn after that, but they don't pay more.
- **Wanted good:** +25% on kills that leave it. **Ring of Greed:** +25%.
- **Chests.** A chest holds the dust of one slime at your stake, plus 2 fragments of one colour. Opening takes 1.5 s, in which you can't move or swing. In 65% of runs one of the chests also holds something to wear.
- **Masters.** Every hit knocks off 25% of a slime's drop at your stake, so the hoard is shared by who did the work. The last blow also pays like a normal kill, and wins the trophy or arm.

Borrowing therefore triples what every kill pays on a 25 purse.

## 8. The market

The Merchant has stalls on every map. A sale sells all you hold of one good, at his price of the moment, less his 5% fee. The fee stays in the vault.

| Good     | Price band (share of par) | Who leaves it                               | A sale worth a purse presses it down |
| -------- | ------------------------- | ------------------------------------------- | ------------------------------------ |
| Dust     | 85% to 100%               | Slimes, Thornlings, Golems, masters, chests | 25%                                  |
| Feathers | 70% to 115%               | Pinchbats, Wisps, Wyrmlings                 | 50%                                  |
| Plate    | 60% to 125%               | Safebacks, Werewolves, Armoured Imps        | 25%                                  |

- **The tide.** Every 10 seconds the price heads for a new mark, drawn by the oracle shortly before, in a straight line, so nobody knows it further ahead than that.
- **Pressure.** Sales press the price down for everyone in the room, to at most 40%, and it eases back about half a percent of par a second. A sale is paid the middle of the price before and after it, so selling in small lots is no better than selling all at once. A sale can't land worse than the price the seller accepted.
- **Wanted good.** One good per run is wanted, and kills that leave it leave 25% more. The page numbers runs by the clock, so it changes every quarter of an hour, the same for everyone, and the square shows it before anyone goes down.
- **Gate sale.** What is still in the pouch at the gate is bought by the Tollkeeper at 80% of the Merchant's price of that moment.
- **Goods left below.** What a hero who falls still carries is lost. The settlement shows it under the total as "Goods left below".

## 9. Loans and the Usurer

| Rule                          | Value                                                                                                                                                                                                                                                        |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| How much                      | Any amount up to 2 purses (50 at 25), once per run, before the gate opens                                                                                                                                                                                    |
| Fee                           | 5%, kept back as he hands it over. Half is burned, half goes to the vault                                                                                                                                                                                    |
| Interest                      | 0.2% of the loan a second, until the gate opens                                                                                                                                                                                                              |
| Called in                     | From gate opening the debt doubles every 30% of the run, until time is up                                                                                                                                                                                    |
| Arm prices                    | The Lash (1 a crack) and the Blade (2 a blow) are added to the debt and do not double. After the Usurer has collected, each is paid at once from what the hero carries. A hero who can't pay can't crack the Lash, and the Blade stops adding to their blows |
| Red line                      | When the debt reaches 85% of what the hero carries, he collects at once                                                                                                                                                                                      |
| Repaying the run's loan early | Not possible: the debt is paid out of what the hero carries when they leave or fall                                                                                                                                                                          |

**Worked example.** Duel, 25 purse, 50 borrowed as the run begins (taken one second later it is 57.1, 114.2 and 228.4):

| Moment           | Debt                        |
| ---------------- | --------------------------- |
| Hands over       | 47.5 (2.5 fee)              |
| Gate opens, 72 s | 57.2                        |
| 126 s            | 114.4                       |
| 180 s, time up   | 228.8, and it grows no more |

In a long room the doublings fall at 180 s and 270 s. Either way there are two doublings, so leaving early is what makes a loan pay.

**Collection.** At the red line the Usurer takes the debt out of what the hero carries, but never more than 85% of it, so a debtor always keeps the rest. Then he comes for them in person:

- He gloats 2 seconds at his stall, then walks 4 tiles a second through walls, for 15 seconds.
- If he reaches the hero, they fall.
- The hero can throw coins in his way, at 5% of what they carry each (at least 1 HELLER). Each throw stops him for 1 second, up to 3 times a chase.
- Whoever he hasn't reached in 15 s stays in the run.
- **Collection clears the debt.** After he has collected, the hero owes nothing, even when the 85% cap meant he took less than the debt. It no longer doubles, no imp comes for them, and the toll holds nothing back for it.

**Imps.** Five seconds after the gate opens, an imp is sent for every hero who still owes. Each blow takes 2% of what they carry as a collection fee (3% alone) and pays nothing off the debt; 10% of it is burned. One hit kills an imp. Another is sent when a slime would be back: 12 seconds, sooner the more the heroes inside owe, and twice as fast with the gate open.

## 10. The gate and settlement

**Toll.** Shown at 25 as a share of the purse. Alone pays 20% of it.

| Moment                              | Rooms of 2 or more | Alone |
| ----------------------------------- | ------------------ | ----- |
| Gate opens                          | 160% = 40          | 8     |
| Falls in a straight line to time up | 10% = 2.5          | 0.5   |
| Climbs during overtime to           | 60% = 15           | 3     |

- The Tollkeeper's Token takes 20% off.
- The toll comes only out of winnings. It is never more than 80% of what the hero carries above their purse and their debt, so whoever made something takes some of it home.
- 5% of a toll is burned; the rest goes to the vault.
- Waiting for the toll to fall is not safe. Bots, imps and thieves may stand right beside the gate. Nothing stands on the tiles a hero leaves from, and whatever cannot be killed, like the hounds, keeps off the tiles around them too, so nobody is walled out.

**What a hero carries.** Purse, plus winnings (sales, spoils, bounties collected), plus the loan. Less the loan fee, wares bought, bounties pledged, coins thrown, what the Usurer collected, imp fees, and what thieves hold.

**Payouts**

| Ending                           | Home                                                                                                                       |
| -------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| Out through the gate             | Carried, less the debt and the toll at that moment                                                                         |
| Fell, or still inside at the end | Carried less the debt when they fell, but never more than 80% of the purse (20 at 25), less any revenge bounty they placed |
| Run never began                  | The purse, in full                                                                                                         |

- Of what a fallen hero loses, 10% is burned (5% if a hero struck them down), and the rest goes to the vault or the killer.
- **The Usurer's cut.** 10% of what came home above the purse, errand refund included, up to what the contract still owes. It goes to the vault and counts toward the contract. A run without profit pays him nothing.
- **Errands.** Each hero may be dealt one job a run. It's one of nine, never the one they had last, and never Rival for a hero alone:
  - Slayer: 10 kills, 14 in long rooms.
  - Kingslayer: strike down the master.
  - Fowler: 4 fliers, 6 in long rooms.
  - Locksmith: open the chests the map asks for.
  - Half Again: home with 150% of the purse.
  - Deep in Debt: borrow the limit and still escape.
  - Smith: sell plate worth 20% of the purse.
  - Armed: escape with an arm found below.
  - Rival: strike down a debtor or the bot in their seat.

  The errand is sealed on MagicBlock's private rollup. A hero who escapes with the job done gets their toll back, less the burned part, up to 10% of the purse (2.5 at 25). While a hero's errand is still out on the private rollup, their payout waits, at most until 20 minutes after the lobby closed; then the crank pays it without the errand.

- **Record.** Every payout notes the run on the wallet's record: runs, escapes, times collected, HELLER won above the purse and lost below it, and the biggest loan carried out through the gate. The rankings in the Pawn Book read it.

## 11. Rivals and bounties

- **Striking a hero down** pays the striker 80% of what the fallen hero loses by it. From a hero who borrowed, the striker gets at most what a bare purse would give: 80% of the 20% of the purse a fall costs, so 4 at 25. A friend can't carry a debtor's loan out past the gate for them.
- **Bounties** (Squad and Full only). One bounty is 10% of the purse (2.5 at 25). All bounties on one head together are at most 50% (12.5). A hero in debt can't place one. It comes out of what the placer carries, and the striker who fells the hunted hero collects it all. A fallen hero may place one bounty on whoever struck them, out of what they kept. A bot can't be hunted, and collects nothing.

## 12. The Merchant's wares and potions

| Ware               | In a run (share of purse, at 25) | In town | Carried | Effect                                                                                 |
| ------------------ | -------------------------------- | ------- | ------- | -------------------------------------------------------------------------------------- |
| Fire flask         | 15% = 3.75                       | 4       | 2       | Thrown 5 tiles. 3 hits to the first monster, a plain blow to the others around         |
| Shade draught      | 20% = 5                          | 5       | 2       | No monster notices the hero for 2.5 s                                                  |
| Writ of Reprieve   | 40% = 10                         | 10      | 1 a run | The blow that would fell the hero leaves them a heart. Does nothing against the Usurer |
| Tollkeeper's Token | 15% = 3.75                       | 4       | 1 a run | 20% off the toll                                                                       |

- Potions are 4 in town, or brewed below from fragments:
  - Healing: 2 hearts.
  - Haste: steps a quarter shorter for 6 s, or until the hero swings.
  - Strength: double damage to monsters for 10 s.
- A hero may drink 2 of each kind in a run (healing 3 in long rooms, Oswin one more of each).
- The town bag holds at most 9 of a kind. What comes back up unused goes back in the bag.

## 13. Pawn tickets and the Pawn Exchange

Whatever a hero carries out (a chest's find, or a master's trophy or arm) is written out as a pawn ticket, a token of its own mint, with a stub the program keeps. Tickets are worn in three slots: hand or belt, pet, arm.

| Ticket                  | Rarity | From              | Slot | Effect                                                                                                                                                                   |
| ----------------------- | ------ | ----------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Ring of Greed           | common | chest             | hand | Kills leave 25% more loot; monsters notice you 2 tiles further off                                                                                                       |
| Muffled Purse           | common | chest             | hand | Monsters notice you 2 tiles later                                                                                                                                        |
| Hound                   | rare   | chest             | pet  | Growls when another hero comes within 10 tiles                                                                                                                           |
| Ferret                  | rare   | chest             | pet  | Runs to a shut chest it can reach in 8 steps, round walls, and waits beside it                                                                                           |
| Crossbow                | epic   | chest             | arm  | Bolt 5 tiles, 0.5 heart off a hero. 15 bolts, 5 a run                                                                                                                    |
| Pike                    | epic   | chest             | arm  | Thrust 2 tiles, throws back 2. 18 thrusts, 6 a run                                                                                                                       |
| The Usurer's Lash       | rare   | Alpha, or a chest | arm  | Crack 3 tiles, drags closer, shakes out 1 HELLER's worth of that monster's own good from the pool. 24 cracks, 8 a run, 1 HELLER each on the debt                         |
| Brimstone Blade         | epic   | Dragon            | arm  | Own blows +1 hit, +0.5 heart on heroes. 18 blows, 6 a run, 2 HELLER each on the debt                                                                                     |
| The Mintmaster's Hammer | gold   | Mintmaster        | arm  | A slam around you, 0.5 heart off heroes; it holds the monsters around for 0.5 s, and what it fells leaves its loot twice. 5 slams; you walk 25% slower while one is left |
| The Alpha's Fang        | gold   | Alpha             | none | Trophy                                                                                                                                                                   |
| The Dragon's Scale      | gold   | Dragon            | none | Trophy                                                                                                                                                                   |

- A run takes an arm's share at the door, used or not. It goes back into the arm only for a hero who leaves the lobby again, or when the run is called off before it begins.
- An arm with nothing left is a keepsake. Its iron can be sold to the Merchant for 2 HELLER, and the ticket is burned.
- A ticket is worn by one hero at a time. It is free again once that run is paid out, or after about a day of slots whatever became of it.
- **Pawn Exchange.** A seller lists a ticket at a price. The buyer pays it: 5% is burned and the seller gets the rest. A listed ticket can't be worn, and the buyer gets it as listed. The Exchange remembers its last 16 sales and the last price of each kind.
- **Names.** 3 to 16 characters (letters, digits and `_`), unique, and changeable about once a day.

## 14. Where it runs

- **Solana (devnet).** Holds what outlasts a run: the HELLER mint, the vault, the faucet, each run's escrow, contracts, records, pawn tickets with stubs and charges, the Exchange, names and the town bag.
- **MagicBlock Ephemeral Rollup.** The run, every player and the monsters are delegated to a rollup for the run. A room chooses Asia, Europe or America. Only MagicBlock's own validators are accepted. Moves are signed by a session key made for the run, so there is no wallet pop-up per step. Each player is committed and undelegated back to Solana to be paid out.
- **Oracle.** MagicBlock's verifiable randomness draws the map, the monsters' and chests' places, the chest find, the master's leavings and every price mark. Each draw is asked for in one transaction and answered in another that only the oracle can sign.
- **Payer service.** Holds the team's sponsor wallet, a wallet with a little SOL and nothing else, so players need no SOL. It signs only this program's instructions, never sees a player's key, and rations each visitor per hour.
- **Crank.** It ticks the monsters, asks the oracle for the tide, starts slow rooms, ends runs at time up and pays every player out with their errand. It also clears left-behind errands and sends walked-away lobbies home. Everything it does is open to anyone by the program's rules, and it holds nothing worth taking. Pages step in for a tick that is late.
- **Sign-in.** By e-mail, with a wallet made for the player, or with their own Solana wallet.

## 15. Design language

- **Words.**
  - Say "pawn tickets", never "cards". The navigation reads Debtors, Pawn Book, Exchange, Rules.
  - The places are "the Pawn Exchange" and "the Pawn Book".
  - A hero who gets out has ESCAPED. A job is an "errand".
  - Sign-in is "e-mail".
- **Colours.**

  | Name      | Hex       | Used for                                  |
  | --------- | --------- | ----------------------------------------- |
  | Night     | `#0e1a1f` | Background                                |
  | Ink       | `#0b1418` | Background                                |
  | Slate     | `#2b4046` | Surfaces                                  |
  | Bone      | `#e8e0cf` | Plain text                                |
  | Mist      | `#a9baba` | Dim text and quotes                       |
  | Verdigris | `#4fa79a` | Frames, main buttons, links and good news |
  | Amber     | `#ffb020` | Only coins and HELLER                     |
  | Ember     | `#ff5c5c` | Danger                                    |
  | Violet    | `#9a6bff` | Only debt, the Usurer and trophies        |
  | Parchment | `#e6d3a3` | Parchment panels                          |

  Green and red mean only up and down, always with ▲ or ▼.

- **Screens.**
  - Landing page.
  - The town square: the Usurer, the Merchant, the Debtors board, the Tollkeeper's gate, the Pawn Exchange, the prices board and the well.
  - Run setup, with the three dungeons and four rooms.
  - The run HUD: purse, hearts, the debt line under the hearts, the gate clock, the hotbar of ability, potions, arm, wares and loan, and the news line.
  - The settlement scroll, with "Goods left below" under the total.
  - The Debtors: the eight heroes and their contracts.
  - The Pawn Book: the pawn tickets, the wallet's record and the rankings.
  - The Exchange: buy and sell.
  - Rules.
