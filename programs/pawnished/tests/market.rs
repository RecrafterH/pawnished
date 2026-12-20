mod common;

use {
    common::*,
    pawnished::{
        accounts, dice::Dice, instruction as ix, monsters::Kind, Market, FEATHER_PRESSURE_BPS,
        GATE_SALE_PERCENT, MASTER_DUST_PERCENT, MAX_PRESSURE_BPS, MERCHANT_FEE_PERCENT,
        PRESSURE_EASE_BPS, PRICE_CEILING_BPS, SALE_PRESSURE_BPS, SLIME_DROP_PERCENT, TICK_SLOTS,
        TIDE_TICKS, TILT_PERCENT,
    },
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;

/// The Merchant's price for a good right now, in hundredths of a percent of par.
fn price_of(w: &World, run: Pubkey, good: Good) -> u64 {
    let state: Run = w.read(Ephemeral, &run);
    w.monsters(run).price(good, state.ticks_at(w.slot()))
}

/// His price for dust, which is what a slime leaves.
fn price(w: &World, run: Pubkey) -> u64 {
    price_of(w, run, Good::Dust)
}

/// The market of dust.
fn dust(w: &World, run: Pubkey) -> Market {
    w.monsters(run).markets[Good::Dust as usize]
}

/// One hero alone at the Merchant's stall with the dust of one slime.
fn at_the_stall_with_dust() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    w.place(run, &host, merchant(RoomSize::Squad));
    (w, host, run)
}

/// The wave of the tide the run is in.
fn wave(w: &World, run: Pubkey) -> u32 {
    w.read::<Run>(Ephemeral, &run).ticks_at(w.slot()) / TIDE_TICKS
}

/// Waits for the next wave and has the oracle send its mark.
fn next_wave(w: &mut World, run: Pubkey) {
    let before = wave(w, run);
    while wave(w, run) == before {
        w.wait_slots(TICK_SLOTS);
    }
    w.ask_tide(run).unwrap();
    w.answer();
}

/// A market with the tide at par and no mark to come.
fn at_par() -> Market {
    Market {
        marks: [10_000; 3],
        ..Market::default()
    }
}

#[test]
fn every_price_stays_between_its_floor_and_its_ceiling_and_moves() {
    let (mut w, _, run) = alone();
    let mut seen = [const { Vec::new() }; 3];
    for _ in 0..12 {
        for _ in 0..TIDE_TICKS {
            for good in Good::ALL {
                let (floor, ceiling) = good.band();
                let now = price_of(&w, run, good);
                assert!((floor..=ceiling).contains(&now), "{good:?} at {now}");
                seen[good as usize].push(now);
            }
            w.wait_slots(TICK_SLOTS);
        }
        w.ask_tide(run).unwrap();
        w.answer();
    }
    for good in Good::ALL {
        // From one tick to the next it never jumps: it is on its way somewhere.
        let (floor, ceiling) = good.band();
        let step = (ceiling - floor) / TIDE_TICKS as u64 + 1;
        let seen = &seen[good as usize];
        assert!(seen
            .windows(2)
            .all(|pair| pair[0].abs_diff(pair[1]) <= step));
        // It uses at least a third of its band.
        let (low, high) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
        assert!(
            high - low > (ceiling - floor) / 3,
            "the price of {good:?} barely moved: {low} to {high}"
        );
    }
    // The three do not move as one.
    assert_ne!(seen[Good::Plate as usize], seen[Good::Feather as usize]);
}

#[test]
fn no_band_reaches_past_the_ceiling_a_run_is_filled_for() {
    for good in Good::ALL {
        let (floor, ceiling) = good.band();
        assert!(floor < ceiling && ceiling <= PRICE_CEILING_BPS);
        // Over a run none is worth more than another.
        assert_eq!(floor + ceiling, 18_500);
    }
}

#[test]
fn two_runs_do_not_share_a_tide() {
    let (mut w, _, run) = alone();
    let other = w.play(RoomSize::Squad, &[Keypair::new()]);
    assert_ne!(dust(&w, run).marks, dust(&w, other).marks);
}

#[test]
fn the_oracle_draws_one_mark_in_every_wave() {
    let (mut w, _, run) = alone();
    // A run begins with the mark it starts at and the two after it.
    let first = dust(&w, run);
    assert_eq!((first.wave, w.monsters(run).tide_asked), (0, 0));
    fails_with(w.ask_tide(run), "AlreadyAsked");

    next_wave(&mut w, run);
    let second = dust(&w, run);
    assert_eq!((second.wave, w.monsters(run).tide_asked), (1, 1));
    assert_eq!(second.marks[..2], first.marks[1..]);
    // Asking again would be a second try at a mark one likes better.
    fails_with(w.ask_tide(run), "AlreadyAsked");
    w.answer();
    assert_eq!(dust(&w, run).marks, second.marks);
}

#[test]
fn a_fresh_mark_does_not_move_the_price_of_the_moment() {
    let (mut w, _, run) = alone();
    for _ in 0..4 {
        next_wave(&mut w, run);
        // Somewhere in the middle of a wave.
        w.wait_slots(13 * TICK_SLOTS);
        let before = price(&w, run);
        let state: Run = w.read(Ephemeral, &run);
        let mut market = dust(&w, run);
        market.turn(
            Good::Dust,
            state.ticks_at(w.slot()) / TIDE_TICKS,
            &mut Dice::new(&[9; 32]),
        );
        assert_eq!(market.price(state.ticks_at(w.slot())), before);
    }
}

#[test]
fn the_tide_stands_still_while_the_oracle_is_silent() {
    let (mut w, _, run) = alone();
    let last = dust(&w, run).marks[2] as u64;
    // Nobody asks. Two waves on, the price has reached the last mark it knows.
    w.wait_slots(2 * TIDE_TICKS as u64 * TICK_SLOTS);
    assert_eq!(price(&w, run), last);
    w.wait_slots(3 * TIDE_TICKS as u64 * TICK_SLOTS);
    assert_eq!(price(&w, run), last);

    // Asked again, the oracle sends it on its way: first to the mark of now,
    // which is where it stands, then on to the new one.
    w.ask_tide(run).unwrap();
    w.answer();
    assert_eq!(dust(&w, run).marks[..2], [last as u16; 2]);
    assert_eq!(price(&w, run), last);
}

#[test]
fn only_the_oracle_turns_the_tide() {
    let (mut w, _, run) = alone();
    let forger = Keypair::new();
    let turn = instruction(
        accounts::TurnTide {
            vrf_program_identity: forger.pubkey(),
            run,
            monsters: monsters_address(&run),
        },
        ix::TurnTide {
            randomness: [0; 32],
        },
    );
    fails_with(w.send_to(Ephemeral, turn, &[&forger]), "ConstraintAddress");
}

#[test]
fn nobody_asks_for_a_mark_once_time_is_up() {
    let (mut w, _, run) = alone();
    w.run_out(run);
    fails_with(w.ask_tide(run), "NotRunning");
}

#[test]
fn the_merchant_pays_his_price_less_his_fee() {
    let (mut w, host, run) = at_the_stall_with_dust();
    let before = price(&w, run);
    w.sell(run, &host, 0).unwrap();

    // The sale pressed the price down as it went, and was paid the middle.
    let pressed = DROP * SALE_PRESSURE_BPS / PURSE;
    let tide = before;
    let went_at = tide * (10_000 - pressed / 2) / 10_000;
    let pouch = w.player(run, &host);
    assert_eq!(
        pouch.heller,
        DROP * went_at / 10_000 * (100 - MERCHANT_FEE_PERCENT) / 100
    );
    assert_eq!(pouch.pouch(), 0);
    assert_eq!(price(&w, run), tide * (10_000 - pressed) / 10_000);

    fails_with(w.sell(run, &host, 0), "NothingToSell");
}

#[test]
fn he_only_buys_at_his_stall() {
    let (mut w, host, run) = at_the_stall_with_dust();
    let (x, y) = merchant(RoomSize::Squad);
    // Right next to the tile in front of him still counts. Two steps off does not.
    w.place(run, &host, (x - 2, y));
    fails_with(w.sell(run, &host, 0), "NoMerchant");
    w.place(run, &host, (x - 1, y));
    w.sell(run, &host, 0).unwrap();
}

#[test]
fn a_seller_names_the_least_they_will_take() {
    let (mut w, host, run) = at_the_stall_with_dust();
    let pressed = DROP * SALE_PRESSURE_BPS / PURSE;
    let paid = DROP * (price(&w, run) * (10_000 - pressed / 2) / 10_000) / 10_000
        * (100 - MERCHANT_FEE_PERCENT)
        / 100;
    fails_with(w.sell(run, &host, paid + 1), "WorseDeal");
    w.sell(run, &host, paid).unwrap();
}

#[test]
fn a_sale_presses_the_price_down_for_the_whole_room_and_it_eases_off() {
    let mut w = World::new();
    let [a, b] = humans();
    let run = w.play(RoomSize::Duel, &[a.insecure_clone(), b.insecure_clone()]);
    let (x, y) = slime(&w, run, 0);
    w.place(run, &a, (x - 1, y));
    hunt(&mut w, run, &a, 0);
    w.place(run, &a, merchant(RoomSize::Duel));

    let state: Run = w.read(Ephemeral, &run);
    let tide = Market {
        pressure: 0,
        ..dust(&w, run)
    };
    let unpressed = |w: &World| tide.price(state.ticks_at(w.slot()));
    assert_eq!(price(&w, run), unpressed(&w));
    w.sell(run, &a, 0).unwrap();
    // The other hero, who sold nothing, finds the price lower too.
    let pressed = DROP * SALE_PRESSURE_BPS / PURSE;
    assert_eq!(price(&w, run), unpressed(&w) * (10_000 - pressed) / 10_000);

    // Half a percent a second, until nothing is left of it.
    w.wait_slots(4 * TICK_SLOTS);
    let left = pressed - 4 * PRESSURE_EASE_BPS;
    assert_eq!(price(&w, run), unpressed(&w) * (10_000 - left) / 10_000);
    w.wait_slots(pressed / PRESSURE_EASE_BPS * TICK_SLOTS);
    assert_eq!(price(&w, run), unpressed(&w));
}

#[test]
fn sales_never_press_the_price_down_by_more_than_the_most() {
    let mut market = at_par();
    // Far more dust than a room could ever hold.
    let went_at = market.sell(Good::Dust, 0, 100 * PURSE, PURSE);
    assert_eq!(market.pressure as u64, MAX_PRESSURE_BPS);
    assert_eq!(went_at, 10_000 - MAX_PRESSURE_BPS / 2);
    assert_eq!(market.price(0), 10_000 - MAX_PRESSURE_BPS);
}

#[test]
fn selling_in_lots_pays_no_more_than_selling_at_once() {
    let whole = at_par().sell(Good::Dust, 0, 4 * DROP, PURSE) * 4 * DROP;
    let mut market = at_par();
    let in_lots: u64 = (0..4)
        .map(|_| market.sell(Good::Dust, 0, DROP, PURSE) * DROP)
        .sum();
    assert!(in_lots <= whole);
}

#[test]
fn nobody_sells_once_they_are_out_or_time_is_up() {
    let (mut w, host, run) = at_the_stall_with_dust();
    w.spirit_away(run, &host);
    fails_with(w.sell(run, &host, 0), "Gone");

    let (mut w, host, run) = at_the_stall_with_dust();
    w.run_out(run);
    fails_with(w.sell(run, &host, 0), "NotRunning");
}

#[test]
fn nobody_sells_for_someone_else() {
    let (mut w, host, run) = at_the_stall_with_dust();
    let thief = Keypair::new();
    let sell = instruction(
        accounts::SellLoot {
            session: thief.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        ix::SellLoot {
            good: Good::Dust,
            min_heller: 0,
        },
    );
    fails_with(w.send_to(Ephemeral, sell, &[&thief]), "ConstraintHasOne");
}

#[test]
fn a_run_can_pay_for_all_its_dust_at_the_ceiling() {
    // The escrow holds the purse and the budget: the dust of the slimes, of
    // the chests and of the Mintmaster, as the biggest loan makes it. No
    // sale can pay more than the ceiling, and the fee only ever takes away
    // from that.
    let (w, _, run) = alone();
    let state: Run = w.read(Ephemeral, &run);
    let map = first_map(RoomSize::Squad);
    let drop = state.slime_drop(state.loan_limit());
    let hoard = RoomSize::Squad.master_health() as u64 * (drop * MASTER_DUST_PERCENT / 100);
    let most_dust = (RoomSize::Squad.paid_kills() + map.chests() as u64) * drop + hoard;
    assert_eq!(state.drop_budget(), most_dust * PRICE_CEILING_BPS / 10_000);
    assert_eq!(w.heller(&escrow_address(&run)), PURSE + state.drop_budget());
}

#[test]
fn the_price_is_worked_out_the_same_way_everywhere() {
    // The page works the price out for itself before a sale is sent. These
    // are the numbers it has to arrive at, too.
    let mut market = Market {
        pressure: 900,
        tick: 100,
        marks: [7_300, 11_900, 6_450],
        wave: 2,
    };
    assert_eq!(
        [80, 99, 130, 159, 160, 400].map(|tick| market.price(tick)),
        [6643, 8631, 9968, 6459, 6333, 6450]
    );
    // The same sale presses feathers down twice as far.
    assert_eq!(
        market.clone().sell(Good::Feather, 130, 3 * DROP, PURSE),
        9335
    );
    assert_eq!(market.sell(Good::Dust, 130, 3 * DROP, PURSE), 9651);
}

#[test]
fn every_kind_of_monster_leaves_a_good_of_its_own() {
    let leaves = |kinds: &[Kind]| kinds.iter().map(|kind| kind.good()).collect::<Vec<_>>();
    assert_eq!(
        leaves(&[Kind::Slime, Kind::Thornling, Kind::Golem, Kind::Mintmaster]),
        [Good::Dust; 4]
    );
    assert_eq!(
        leaves(&[Kind::Safeback, Kind::Werewolf, Kind::Armoured]),
        [Good::Plate; 3]
    );
    assert_eq!(
        leaves(&[Kind::Pinchbat, Kind::Wisp, Kind::Wyrmling]),
        [Good::Feather; 3]
    );
}

#[test]
fn a_kill_leaves_the_good_of_its_kind_and_more_of_the_one_the_run_is_after() {
    let (w, host, run) = alone();
    let mut state = w.run(run);
    let mut monsters = w.monsters(run);
    monsters.list[NEAR].kind = Kind::Safeback;

    // In a run that is after feathers.
    state.run_id = Good::Feather as u64;
    let mut hero = w.player(run, &host);
    monsters.leave_loot(&state, &mut hero, NEAR);
    assert_eq!(hero.loot, [0, DROP, 0]);

    // The same kill in a run that is after plate.
    state.run_id = Good::Plate as u64;
    let mut monsters = w.monsters(run);
    monsters.list[NEAR].kind = Kind::Safeback;
    let mut hero = w.player(run, &host);
    monsters.leave_loot(&state, &mut hero, NEAR);
    assert_eq!(hero.loot, [0, DROP * (100 + TILT_PERCENT) / 100, 0]);
    // It comes out of what the run's monsters have to give, like the rest.
    assert_eq!(monsters.loot_left, state.loot_budget() - hero.loot[1]);
}

#[test]
fn the_good_a_run_is_after_goes_round_with_its_number() {
    let (w, _, run) = alone();
    let mut state = w.run(run);
    // The tests play run number one, which is after plate: a slime's dust
    // is what it always was.
    assert_eq!(state.wanted(), Good::Plate);
    let wanted = [3, 4, 5, 6].map(|number| {
        state.run_id = number;
        state.wanted()
    });
    assert_eq!(wanted, [Good::Dust, Good::Plate, Good::Feather, Good::Dust]);
}

/// One hero alone at the Merchant's stall with a slime's worth of every good.
fn at_the_stall_with_everything() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    w.set_player(run, &host, |player| player.loot = [DROP; 3]);
    w.place(run, &host, merchant(RoomSize::Squad));
    (w, host, run)
}

#[test]
fn a_sale_of_one_good_leaves_the_others_and_their_prices_alone() {
    let (mut w, host, run) = at_the_stall_with_everything();
    let before = Good::ALL.map(|good| price_of(&w, run, good));
    w.sell_good(run, &host, Good::Plate, 0).unwrap();

    assert_eq!(w.player(run, &host).loot, [DROP, 0, DROP]);
    let after = Good::ALL.map(|good| price_of(&w, run, good));
    assert_eq!((after[0], after[2]), (before[0], before[2]));
    let pressed = DROP * SALE_PRESSURE_BPS / PURSE;
    assert_eq!(after[1], before[1] * (10_000 - pressed) / 10_000);
    fails_with(w.sell_good(run, &host, Good::Plate, 0), "NothingToSell");
}

#[test]
fn a_sale_of_feathers_presses_their_price_down_twice_as_far() {
    let (mut w, host, run) = at_the_stall_with_everything();
    let before = price_of(&w, run, Good::Feather);
    w.sell_good(run, &host, Good::Feather, 0).unwrap();
    let pressed = DROP * FEATHER_PRESSURE_BPS / PURSE;
    assert_eq!(pressed, 2 * (DROP * SALE_PRESSURE_BPS / PURSE));
    assert_eq!(
        price_of(&w, run, Good::Feather),
        before * (10_000 - pressed) / 10_000
    );
}

#[test]
fn the_tollkeeper_pays_for_every_good_at_its_own_price() {
    let (w, host, run) = at_the_stall_with_everything();
    let state = w.run(run);
    let each: u64 = Good::ALL
        .map(|good| DROP * price_of(&w, run, good) / 10_000 * GATE_SALE_PERCENT / 100)
        .iter()
        .sum();
    let loot = w.player(run, &host).loot;
    assert_eq!(state.gate_sale(&loot, &w.monsters(run), w.slot()), each);
}
