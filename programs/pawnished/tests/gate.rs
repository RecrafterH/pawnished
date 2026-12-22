mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, Monsters},
        BOT_HEALTH, DEATH_BURN_PERCENT, GATE_SALE_PERCENT, HELLER, IMP_HEALTH,
        KEPT_ON_DEATH_PERCENT, PINCHBAT_HEALTH, SLIME_DROP_PERCENT, SOLO_TOLL_PERCENT,
        TOLL_BURN_PERCENT, TOLL_CAP_PERCENT, TOLL_END_PERCENT, TOLL_START_PERCENT,
    },
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;

/// One hero alone who has killed a slime and stands at the gate with its
/// dust, late enough to afford the toll.
fn at_the_gate_with_a_drop() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    wait_at_the_gate(&mut w, run, &host, 60);
    (w, host, run)
}

/// What the Tollkeeper pays right now for the dust of that one slime.
fn for_the_dust(w: &World, run: Pubkey) -> u64 {
    let state: Run = w.read(Ephemeral, &run);
    state.gate_sale(&[DROP, 0, 0], &w.monsters(run), w.slot())
}

#[test]
fn the_toll_falls_in_a_straight_line_while_the_gate_is_open() {
    let (w, _, run) = alone();
    let state: Run = w.read(Ephemeral, &run);
    let (opens, ends) = (state.gate_opens_at_slot(), state.time_up_slot());
    let (start, end) = (
        PURSE * TOLL_START_PERCENT / 100,
        PURSE * TOLL_END_PERCENT / 100,
    );

    assert_eq!(state.toll(opens), start);
    assert_eq!(state.toll((opens + ends) / 2), (start + end) / 2);
    assert_eq!(state.toll(ends), end);
}

#[test]
fn a_hero_alone_pays_half_the_toll() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    let state: Run = w.read(Ephemeral, &run);

    let start = PURSE * TOLL_START_PERCENT / 100;
    assert_eq!(
        state.toll(state.gate_opens_at_slot()),
        start * SOLO_TOLL_PERCENT / 100
    );
}

#[test]
fn the_gate_is_shut_until_it_opens() {
    let (mut w, host, run) = alone();
    let state: Run = w.read(Ephemeral, &run);
    walk_to(&mut w, run, &host, gate(state.room));
    w.svm.warp_to_slot(state.gate_opens_at_slot() - 1);
    w.catch_up(run);
    fails_with(w.leave_run(run, &host, 0), "GateClosed");
}

#[test]
fn nobody_leaves_from_anywhere_but_the_gate() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    step(&mut w, run, &host, Direction::Down);
    w.catch_up(run);
    fails_with(w.leave_run(run, &host, 0), "NotAtGate");
}

#[test]
fn nobody_leaves_ahead_of_the_monsters() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    w.wait_slots(pawnished::TICK_SLOTS);
    fails_with(w.leave_run(run, &host, 0), "TicksBehind");
    w.catch_up(run);
    w.leave_run(run, &host, 0).unwrap();
}

#[test]
fn the_toll_takes_at_most_four_fifths_of_what_was_made_below() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    // One slime's dust is less than the toll: four fifths of it go, the rest comes home.
    let sold = for_the_dust(&w, run);
    assert!(sold > 0 && sold < w.run(run).toll(w.slot()));
    let toll = sold * TOLL_CAP_PERCENT / 100;
    assert_eq!(w.toll_due(run, &host), toll);
    let home = PURSE + sold - toll;
    assert!(home > PURSE);
    fails_with(w.leave_run(run, &host, home + 1), "WorseDeal");
    w.leave_run(run, &host, home).unwrap();
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    // The purse they came down with is theirs again, and a fifth of what they made,
    // less the Usurer's cut of that.
    let cut = (sold - toll) * pawnished::CUT_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET + sold - toll - cut);
}

#[test]
fn whoever_made_nothing_leaves_with_their_purse() {
    let (mut w, host, run) = alone();
    // Right when the gate opens, when the toll is at its highest.
    wait_at_the_gate(&mut w, run, &host, 0);
    assert_eq!(w.toll_due(run, &host), 0);
    w.leave_run(run, &host, PURSE).unwrap();
}

#[test]
fn whoever_made_enough_pays_the_whole_toll() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    w.set_player(run, &host, |player| player.heller = 2 * PURSE);
    let toll = w.run(run).toll(w.slot());
    assert_eq!(w.toll_due(run, &host), toll);
    let home = 3 * PURSE + for_the_dust(&w, run) - toll;
    fails_with(w.leave_run(run, &host, home + 1), "WorseDeal");
    w.leave_run(run, &host, home).unwrap();
}

#[test]
fn a_hero_names_the_least_they_will_take_home() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    let home = PURSE + for_the_dust(&w, run) - w.toll_due(run, &host);
    fails_with(w.leave_run(run, &host, home + 1), "WorseDeal");
    w.leave_run(run, &host, home).unwrap();
}

#[test]
fn whoever_leaves_takes_home_what_they_carry_less_the_toll() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    // Winnings enough for the toll, so that it shows where the toll goes.
    w.set_player(run, &host, |player| player.heller = PURSE);
    let toll = w.toll_due(run, &host);
    assert_eq!(toll, w.read::<Run>(Ephemeral, &run).toll(w.slot()));
    // The Tollkeeper buys the dust, for less than the Merchant would pay.
    let sold = for_the_dust(&w, run);
    let state: Run = w.read(Ephemeral, &run);
    let price = w.monsters(run).price(Good::Dust, state.ticks_at(w.slot()));
    assert_eq!(sold, DROP * price / 10_000 * GATE_SALE_PERCENT / 100);
    w.leave_run(run, &host, 0).unwrap();
    let left = w.player(run, &host);
    // What the dust fetched stays on their account as a figure of its own.
    assert_eq!(
        (left.pouch(), left.heller, left.gate_sale),
        (0, PURSE + sold, sold)
    );
    // The toll goes on falling for those still inside. Not for them.
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);

    let burned = toll * TOLL_BURN_PERCENT / 100;
    // The Usurer takes his cut of the profit, and it reaches the vault.
    let cut = (PURSE + sold - toll) * pawnished::CUT_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET + PURSE + sold - toll - cut);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
    assert_eq!(
        w.heller(&vault_address()),
        VAULT - PURSE - sold + toll + cut - burned
    );
    assert_eq!(w.balance(&escrow_address(&run)), 0);
}

#[test]
fn whoever_has_left_takes_no_further_part() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    w.leave_run(run, &host, 0).unwrap();

    fails_with(w.leave_run(run, &host, 0), "Gone");
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Direction::Down, number), "Gone");
    fails_with(w.attack(run, &host, Direction::Down, number), "Gone");
}

#[test]
fn a_run_can_be_settled_once_everyone_is_out() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    fails_with(w.settle(run), "NotOver");
    w.leave_run(run, &host, 0).unwrap();
    // Long before time is up.
    w.bring_home(run, &[host.pubkey()]);
    assert!(w.pocket(&host.pubkey()) > POCKET - PURSE);
}

#[test]
fn the_monsters_lose_interest_in_those_who_left() {
    // No slime comes near the gate on its own, so the hero is marked as
    // gone where they stand: with a slime right below, about to wind up.
    let (mut w, host, run) = slime_at_their_feet();
    w.spirit_away(run, &host);

    let slime_was = slime(&w, run, NEAR);
    w.ticks(run, 8);
    assert_eq!(w.monsters(run).damage[0], 0);
    assert_eq!(slime(&w, run, NEAR), slime_was);
}

#[test]
fn whoever_is_still_inside_when_the_run_ends_is_treated_as_fallen() {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    retreat(&mut w, run, &host);
    // Tough enough to outlast the hounds.
    w.set_monsters(run, |monsters| monsters.health[0] = u16::MAX);
    w.run_out(run);
    assert!(!w.monsters(run).is_dead(0));
    // The dust in the pouch was never HELLER, so it is simply gone.
    assert_eq!(w.player(run, &host).pouch(), DROP);
    w.bring_home(run, &[host.pubkey()]);

    let kept = PURSE * KEPT_ON_DEATH_PERCENT / 100;
    let burned = (PURSE - kept) * DEATH_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + kept);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
    assert_eq!(w.heller(&vault_address()), VAULT + PURSE - kept - burned);
}

#[test]
fn no_monster_steps_onto_the_tiles_by_the_gate() {
    let (mut w, host, run) = alone();
    let map = first_map(RoomSize::Squad);
    let (x, y) = gate(RoomSize::Squad);
    walk_to(&mut w, run, &host, (x, y));
    // A slime straight below them, with a clear way up.
    assert!((1..=4).all(|far| !map.is_wall(x, y + far)));
    w.set_monsters(run, |monsters| {
        (monsters.list[0].x, monsters.list[0].y) = (x, y + 4)
    });
    w.catch_up(run);

    // It comes as near as it may, and its leap still reaches them from there.
    let hurt = w.monsters(run).damage[0];
    for _ in 0..40 {
        w.ticks(run, 1);
        let list = w.monsters(run).list;
        assert!(list.iter().all(|m| m.health == 0 || !map.by_gate(m.x, m.y)));
    }
    assert_eq!(slime(&w, run, 0), (x, y + 2));
    assert!(w.monsters(run).damage[0] > hurt);
}

/// A hero on the floor in front of the open gate, and nothing alive down
/// there but one `kind` four tiles below them.
fn waiting_at_the_gate_with(kind: Kind, health: u8) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    wait_at_the_gate(&mut w, run, &host, 0);
    let (x, y) = gate(RoomSize::Squad);
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            monster.health = 0;
        }
        monsters.list[NEAR] = Monster {
            kind,
            x,
            y: y + 4,
            health,
            // What a hound keeps there is how lost it is, not a tile.
            home: (kind != Kind::Hound).then_some([x, y + 4]),
            ..Default::default()
        };
    });
    w.catch_up(run);
    (w, host, run)
}

/// Lets the one monster come on until it has hurt, robbed or charged the
/// hero, and says whether it did. It never stands on a tile a hero leaves
/// from.
fn gets_at_them(w: &mut World, run: Pubkey) -> bool {
    let map = first_map(RoomSize::Squad);
    let marks = |m: &Monsters| (m.damage[0], m.stolen[0], m.fees[0]);
    let before = marks(&w.monsters(run));
    for _ in 0..60 {
        w.ticks(run, 1);
        let monsters = w.monsters(run);
        let monster = monsters.list[NEAR];
        assert!(!map.at_gate(monster.x, monster.y));
        if marks(&monsters) != before {
            return true;
        }
    }
    false
}

#[test]
fn a_bot_strikes_a_hero_waiting_at_the_gate() {
    let (mut w, host, run) = waiting_at_the_gate_with(Kind::Bot, BOT_HEALTH);
    assert!(gets_at_them(&mut w, run));
    // It stands beside them, and the way out is still theirs.
    w.leave_run(run, &host, 0).unwrap();
}

#[test]
fn a_pinchbat_robs_a_hero_waiting_at_the_gate() {
    let (mut w, _, run) = waiting_at_the_gate_with(Kind::Pinchbat, PINCHBAT_HEALTH);
    assert!(gets_at_them(&mut w, run));
    assert!(w.monsters(run).stolen[0] > 0);
}

#[test]
fn an_imp_comes_for_a_debtor_waiting_at_the_gate() {
    let (mut w, host, run) = waiting_at_the_gate_with(Kind::Imp, IMP_HEALTH);
    w.set_player(run, &host, |player| player.borrowed = HELLER);
    assert!(gets_at_them(&mut w, run));
    assert!(w.monsters(run).fees[0] > 0);
}

#[test]
fn a_hound_charges_a_hero_waiting_at_the_gate_from_where_it_may_stand() {
    let (mut w, _, run) = waiting_at_the_gate_with(Kind::Hound, u8::MAX);
    let map = first_map(RoomSize::Squad);
    let (mut bitten, mut was) = (false, slime(&w, run, NEAR));
    for _ in 0..60 {
        w.ticks(run, 1);
        let monsters = w.monsters(run);
        let hound = monsters.list[NEAR];
        // Never beside the gate, and never sent off to another lair.
        assert!(!map.by_gate(hound.x, hound.y));
        assert!(hound.x.abs_diff(was.0) + hound.y.abs_diff(was.1) <= 1);
        was = (hound.x, hound.y);
        bitten |= monsters.damage[0] > 0;
    }
    assert!(bitten);
}
