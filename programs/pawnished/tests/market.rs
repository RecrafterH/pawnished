mod common;

use {
    common::*,
    pawnished::{
        accounts, dice::Dice, instruction as ix, Market, MASTER_DUST_PERCENT, MAX_PRESSURE_BPS,
        MERCHANT_FEE_PERCENT, PRESSURE_EASE_BPS, PRICE_CEILING_BPS, PRICE_FLOOR_BPS,
        SALE_PRESSURE_BPS, SLIME_DROP_PERCENT, TICK_SLOTS, TIDE_TICKS,
    },
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;

/// The Merchant's price right now, in hundredths of a percent of par.
fn price(w: &World, run: Pubkey) -> u64 {
    let state: Run = w.read(Ephemeral, &run);
    state.dust_price(&w.monsters(run).market, w.slot())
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
fn the_price_stays_between_its_floor_and_its_ceiling_and_moves() {
    let (mut w, _, run) = alone();
    let mut seen = Vec::new();
    for _ in 0..12 {
        for _ in 0..TIDE_TICKS {
            let now = price(&w, run);
            assert!((PRICE_FLOOR_BPS..=PRICE_CEILING_BPS).contains(&now));
            seen.push(now);
            w.wait_slots(TICK_SLOTS);
        }
        w.ask_tide(run).unwrap();
        w.answer();
    }
    // From one tick to the next it never jumps: it is on its way somewhere.
    let step = (PRICE_CEILING_BPS - PRICE_FLOOR_BPS) / TIDE_TICKS as u64 + 1;
    assert!(seen
        .windows(2)
        .all(|pair| pair[0].abs_diff(pair[1]) <= step));
    let (low, high) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
    assert!(
        high - low > 1_000,
        "the price barely moved: {low} to {high}"
    );
}

#[test]
fn two_runs_do_not_share_a_tide() {
    let (mut w, _, run) = alone();
    let other = w.play(RoomSize::Squad, &[Keypair::new()]);
    assert_ne!(w.monsters(run).market.marks, w.monsters(other).market.marks);
}

#[test]
fn the_oracle_draws_one_mark_in_every_wave() {
    let (mut w, _, run) = alone();
    // A run begins with the mark it starts at and the two after it.
    let first = w.monsters(run).market;
    assert_eq!((first.wave, first.asked), (0, 0));
    fails_with(w.ask_tide(run), "AlreadyAsked");

    next_wave(&mut w, run);
    let second = w.monsters(run).market;
    assert_eq!((second.wave, second.asked), (1, 1));
    assert_eq!(second.marks[..2], first.marks[1..]);
    // Asking again would be a second try at a mark one likes better.
    fails_with(w.ask_tide(run), "AlreadyAsked");
    w.answer();
    assert_eq!(w.monsters(run).market.marks, second.marks);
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
        let mut market = w.monsters(run).market;
        market.turn(
            state.ticks_at(w.slot()) / TIDE_TICKS,
            &mut Dice::new(&[9; 32]),
        );
        assert_eq!(market.price(state.ticks_at(w.slot())), before);
    }
}

#[test]
fn the_tide_stands_still_while_the_oracle_is_silent() {
    let (mut w, _, run) = alone();
    let last = w.monsters(run).market.marks[2] as u64;
    // Nobody asks. Two waves on, the price has reached the last mark it knows.
    w.wait_slots(2 * TIDE_TICKS as u64 * TICK_SLOTS);
    assert_eq!(price(&w, run), last);
    w.wait_slots(3 * TIDE_TICKS as u64 * TICK_SLOTS);
    assert_eq!(price(&w, run), last);

    // Asked again, the oracle sends it on its way: first to the mark of now,
    // which is where it stands, then on to the new one.
    w.ask_tide(run).unwrap();
    w.answer();
    let market = w.monsters(run).market;
    assert_eq!(market.marks[..2], [last as u16; 2]);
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
    assert_eq!(pouch.dust, 0);
    assert_eq!(price(&w, run), tide * (10_000 - pressed) / 10_000);

    fails_with(w.sell(run, &host, 0), "NoDust");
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
        ..w.monsters(run).market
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
    let went_at = market.sell(0, 100 * PURSE, PURSE);
    assert_eq!(market.pressure as u64, MAX_PRESSURE_BPS);
    assert_eq!(went_at, 10_000 - MAX_PRESSURE_BPS / 2);
    assert_eq!(market.price(0), 10_000 - MAX_PRESSURE_BPS);
}

#[test]
fn selling_in_lots_pays_no_more_than_selling_at_once() {
    let whole = at_par().sell(0, 4 * DROP, PURSE) * 4 * DROP;
    let mut market = at_par();
    let in_lots: u64 = (0..4).map(|_| market.sell(0, DROP, PURSE) * DROP).sum();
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
        accounts::SellDust {
            session: thief.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        ix::SellDust { min_heller: 0 },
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
        asked: 2,
    };
    assert_eq!(
        [80, 99, 130, 159, 160, 400].map(|tick| market.price(tick)),
        [6643, 8631, 9968, 6459, 6333, 6450]
    );
    assert_eq!(market.sell(130, 3 * DROP, PURSE), 9651);
}
