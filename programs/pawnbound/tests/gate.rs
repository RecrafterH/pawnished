mod common;

use {
    common::*,
    pawnbound::{
        DEATH_BURN_PERCENT, KEPT_ON_DEATH_PERCENT, SLIME_DROP_PERCENT, SOLO_TOLL_PERCENT,
        TOLL_BURN_PERCENT, TOLL_END_PERCENT, TOLL_START_PERCENT,
    },
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;

/// One hero alone on the squad map who has killed a slime and stands at the
/// gate, late enough to afford the toll.
fn at_the_gate_with_a_drop() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    wait_at_the_gate(&mut w, run, &host, 60);
    (w, host, run)
}

#[test]
fn the_toll_falls_in_a_straight_line_while_the_gate_is_open() {
    let (w, _, run) = alone();
    let state: Run = w.read(Ephemeral, &run);
    let (opens, ends) = (state.gate_opens_at_slot(), state.ends_at_slot);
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
    w.wait_slots(pawnbound::TICK_SLOTS);
    fails_with(w.leave_run(run, &host, 0), "TicksBehind");
    w.catch_up(run);
    w.leave_run(run, &host, 0).unwrap();
}

#[test]
fn the_toll_has_to_be_covered() {
    let (mut w, host, run) = alone();
    // Right when the gate opens the toll is more than a purse.
    wait_at_the_gate(&mut w, run, &host, 0);
    fails_with(w.leave_run(run, &host, 0), "CannotPay");
}

#[test]
fn a_hero_names_the_least_they_will_take_home() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    let home = PURSE + DROP - w.read::<Run>(Ephemeral, &run).toll(w.slot());
    fails_with(w.leave_run(run, &host, home + 1), "WorseDeal");
    w.leave_run(run, &host, home).unwrap();
}

#[test]
fn whoever_leaves_takes_home_what_they_carry_less_the_toll() {
    let (mut w, host, run) = at_the_gate_with_a_drop();
    let toll = w.read::<Run>(Ephemeral, &run).toll(w.slot());
    w.leave_run(run, &host, 0).unwrap();
    // The toll goes on falling for those still inside. Not for them.
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);

    let burned = toll * TOLL_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET + DROP - toll);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
    assert_eq!(w.heller(&vault_address()), VAULT - DROP + toll - burned);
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
    let address = player_address(&run, &host.pubkey());
    let mut account = w.svm.ephemeral().get_account(&address).unwrap();
    // `left_at_slot` is the last field before the bump.
    let at = account.data.len() - 9;
    account.data[at..at + 8].copy_from_slice(&w.slot().to_le_bytes());
    w.svm.ephemeral_mut().set_account(address, account).unwrap();
    assert_eq!(w.player(run, &host).left_at_slot, w.slot());

    let slime_was = slime(&w, run, NEAR);
    w.ticks(run, 8);
    assert_eq!(w.monsters(run).damage[0], 0);
    assert_eq!(slime(&w, run, NEAR), slime_was);
}

#[test]
fn whoever_is_still_inside_when_time_is_up_is_treated_as_fallen() {
    let (mut w, host, run) = slime_at_their_feet();
    hunt(&mut w, run, &host, NEAR);
    retreat(&mut w, run, &host);
    w.run_out(run);
    assert!(!w.monsters(run).is_dead(0));
    w.bring_home(run, &[host.pubkey()]);

    let kept = PURSE * KEPT_ON_DEATH_PERCENT / 100;
    let burned = (PURSE - kept + DROP) * DEATH_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + kept);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
    assert_eq!(w.heller(&vault_address()), VAULT + PURSE - kept - burned);
}
