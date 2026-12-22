mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, IMPS},
        COLLECTION_FEE_BURN_PERCENT, COLLECTION_FEE_PERCENT, IMP_AFTER_GATE_TICKS, IMP_HEALTH,
        IMP_REST_TICKS, IMP_WINDUP_TICKS, RESPAWN_TICKS, SOLO_COLLECTION_FEE_PERCENT, TICK_SLOTS,
        WAKE_DISTANCE,
    },
    Direction::Up,
};

const LOAN: u64 = PURSE;
/// A loan small enough to stay under the red line when it doubles.
const SMALL: u64 = PURSE * 2 / 5;
const HELLER: u64 = pawnished::HELLER;

/// One hero alone on the squad map, who borrows `loan` if it is any, cannot
/// be killed, and stands shielded in front of the gate, where no imp gets
/// at them, until `slots` after it has opened.
fn after_the_gate(loan: u64, slots: u64) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    if loan > 0 {
        walk_to(&mut w, run, &host, first_map(RoomSize::Squad).stalls()[0]);
        w.borrow(run, &host, loan).unwrap();
    }
    walk_to(&mut w, run, &host, gate(RoomSize::Squad));
    shield(&mut w, run);
    w.set_monsters(run, |monsters| monsters.health[0] = u16::MAX);
    // The imps are sent a little after the gate has opened.
    let sent = w.run(run).gate_opens_at_slot() + IMP_AFTER_GATE_TICKS as u64 * TICK_SLOTS;
    w.svm.warp_to_slot(sent + slots);
    w.catch_up(run);
    w.ticks(run, 1);
    (w, host, run)
}

fn imps(w: &World, run: Pubkey) -> Vec<Monster> {
    let list = w.monsters(run).list;
    let awake = list.into_iter().filter(|m| m.health > 0);
    awake.filter(|m| m.kind == Kind::Imp).collect()
}

/// An imp on (8, 4), below a hero on (8, 3) who owes `loan`.
fn at_their_feet(loan: u64) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = slime_at_their_feet();
    w.set_player(run, &host, |player| player.borrowed = loan);
    w.set_monsters(run, |monsters| {
        monsters.list[NEAR] = Monster {
            kind: Kind::Imp,
            x: 8,
            y: 4,
            health: IMP_HEALTH,
            ..Default::default()
        };
    });
    (w, host, run)
}

#[test]
fn nobody_is_sent_after_a_hero_who_owes_nothing() {
    let (w, _, run) = after_the_gate(0, 0);
    assert!(imps(&w, run).is_empty());
}

#[test]
fn an_imp_comes_for_a_debtor_soon_after_the_gate_opens() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, first_map(RoomSize::Squad).stalls()[0]);
    w.borrow(run, &host, LOAN).unwrap();
    let sent = w.run(run).gate_opens_at_slot() + IMP_AFTER_GATE_TICKS as u64 * TICK_SLOTS;
    w.svm.warp_to_slot(sent - 2 * TICK_SLOTS);
    w.catch_up(run);
    assert!(imps(&w, run).is_empty());

    // Whatever the slimes did to them meanwhile, they are still inside.
    w.set_monsters(run, |monsters| monsters.damage[0] = 0);
    let hero = position(&w, run, &host);
    w.ticks(run, 3);
    let imp = w.monsters(run).list[IMPS];
    assert_eq!(imps(&w, run).len(), 1);
    assert_eq!((imp.kind, imp.health), (Kind::Imp, IMP_HEALTH));

    // Out of a lair they could not see, and from there it comes for them.
    let [x, y] = imp.home.unwrap();
    assert!(first_map(RoomSize::Squad).lairs().contains(&(x, y)));
    let gap = |(x, y): (u8, u8)| x.abs_diff(hero.0) + y.abs_diff(hero.1);
    assert!(gap((x, y)) >= WAKE_DISTANCE);
    w.ticks(run, 4);
    assert!(gap(slime(&w, run, IMPS)) < gap((x, y)));
}

#[test]
fn its_blow_takes_a_fee_and_neither_health_nor_any_of_the_debt() {
    let (mut w, host, run) = at_their_feet(LOAN);
    let (state, player) = (w.run(run), w.player(run, &host));
    let carried = state.carried(&player, &w.monsters(run));
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[NEAR].aim, Some(Up));
    w.ticks(run, IMP_WINDUP_TICKS as u32 - 1);
    assert_eq!(w.monsters(run).fees[0], 0);
    w.ticks(run, 1);

    let monsters = w.monsters(run);
    let fee = carried * COLLECTION_FEE_PERCENT / 100;
    assert_eq!((monsters.fees[0], monsters.damage[0]), (fee, 0));
    assert_eq!(state.carried(&player, &monsters), carried - fee);
    assert_eq!(monsters.collected[0], 0);
    assert_eq!(w.player(run, &host).borrowed, LOAN);
}

#[test]
fn alone_the_fee_is_higher() {
    assert_eq!(
        RoomSize::Solo.collection_fee_percent(),
        SOLO_COLLECTION_FEE_PERCENT
    );
    assert_eq!(
        RoomSize::Squad.collection_fee_percent(),
        COLLECTION_FEE_PERCENT
    );
}

#[test]
fn a_tenth_of_the_fees_is_burned_and_the_rest_stays_with_the_vault() {
    // Out through the gate late, when the toll is low.
    let (mut w, host, run) = alone();
    wait_at_the_gate(&mut w, run, &host, 90);
    w.spirit_away(run, &host);
    let (state, player) = (w.run(run), w.player(run, &host));
    let (home, burned) = state.payout(&player, &w.monsters(run));
    w.set_monsters(run, |monsters| monsters.fees[0] = HELLER);
    assert_eq!(
        state.payout(&player, &w.monsters(run)),
        (
            home - HELLER,
            burned + HELLER * COLLECTION_FEE_BURN_PERCENT / 100
        )
    );
}

#[test]
fn it_is_done_with_a_hero_the_usurer_has_collected_from() {
    let (mut w, _, run) = at_their_feet(LOAN);
    w.set_monsters(run, |monsters| monsters.collected[0] = 1);
    w.ticks(run, 2 * IMP_WINDUP_TICKS as u32);
    let monsters = w.monsters(run);
    assert_eq!((monsters.list[NEAR].aim, monsters.fees[0]), (None, 0));
}

#[test]
fn their_own_imp_is_gone_once_the_debt_is_settled() {
    let (mut w, _, run) = after_the_gate(SMALL, 0);
    assert_eq!(imps(&w, run).len(), 1);
    w.set_monsters(run, |monsters| monsters.collected[0] = 1);
    w.ticks(run, 1);
    assert!(imps(&w, run).is_empty());
}

#[test]
fn it_has_no_business_with_a_hero_who_owes_nothing() {
    let (mut w, _, run) = at_their_feet(0);
    w.ticks(run, 2 * IMP_WINDUP_TICKS as u32);
    let monsters = w.monsters(run);
    assert_eq!((monsters.list[NEAR].aim, monsters.fees[0]), (None, 0));
}

#[test]
fn after_a_grab_it_stands_still_for_a_second() {
    let (mut w, host, run) = at_their_feet(LOAN);
    w.ticks(run, 1);
    // They are three tiles off by the time it grabs, and it misses.
    w.place(run, &host, (11, 3));
    w.ticks(run, IMP_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).fees[0], 0);

    w.ticks(run, IMP_REST_TICKS as u32 - 1);
    assert_eq!(slime(&w, run, NEAR), (8, 4));
    w.ticks(run, 2);
    assert_ne!(slime(&w, run, NEAR), (8, 4));
}

#[test]
fn killing_one_pays_nothing() {
    let (mut w, host, run) = at_their_feet(LOAN);
    swing(&mut w, run, &host, Direction::Down).unwrap();
    assert_eq!(w.monsters(run).list[NEAR].health, 0);
    let player = w.player(run, &host);
    assert_eq!((player.pouch(), player.fragments), (0, [0; 3]));
}

#[test]
fn another_is_sent_once_a_dead_one_has_rested() {
    let (mut w, _, run) = after_the_gate(SMALL, 0);
    assert_eq!(imps(&w, run).len(), 1);
    w.set_monsters(run, |monsters| {
        (monsters.list[IMPS].health, monsters.list[IMPS].wait) = (0, RESPAWN_TICKS);
    });

    // With the gate open the dead rest half as long, and no shorter.
    w.ticks(run, RESPAWN_TICKS as u32 / 4);
    assert!(imps(&w, run).is_empty());
    w.ticks(run, RESPAWN_TICKS as u32 / 4 + 1);
    assert_eq!(imps(&w, run).len(), 1);
}

#[test]
fn one_who_lives_is_not_joined_by_another() {
    let slots = RoomSize::Squad.call_in_slots();
    let (w, _, run) = after_the_gate(SMALL, slots + TICK_SLOTS);
    assert_eq!(w.monsters(run).collected[0], 0);
    assert_eq!(imps(&w, run).len(), 1);
}
