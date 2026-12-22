mod common;

use {
    common::*,
    pawnished::{
        accounts, instruction as ix, COLLECTION_TICKS, HELLER, KEPT_ON_DEATH_PERCENT,
        LIQUIDATION_PERCENT, LOAN_FEE_BURN_PERCENT, LOAN_FEE_PERCENT, LOAN_PURSES, MAX_THROWS,
        THROW_HOLD_TICKS, THROW_PERCENT, USURER_STEP_TICKS, USURER_WARNING_TICKS,
    },
};

const LOAN: u64 = LOAN_PURSES * PURSE;
/// A loan the first call takes over the line, but not over what they carry.
const SMALL: u64 = PURSE * 14 / 25;
const WARNING: u32 = USURER_WARNING_TICKS as u32;
const STEP: u32 = USURER_STEP_TICKS as u32;

/// One hero alone on the squad map borrows `loan`, walks to `wait_at` and
/// stands there until one tick before the loans are called in.
fn before_the_call(loan: u64, wait_at: (u8, u8)) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, first_map(RoomSize::Squad).stalls()[0]);
    w.borrow(run, &host, loan).unwrap();
    shield(&mut w, run);
    walk_to(&mut w, run, &host, wait_at);
    let state: Run = w.read(Ephemeral, &run);
    let call = state.gate_opens_at_slot() + state.room.call_in_slots();
    w.svm.warp_to_slot(call - 1);
    w.catch_up(run);
    (w, host, run)
}

/// How far the Usurer is from a hero, in steps.
fn gap(w: &World, run: Pubkey, who: &Keypair) -> u8 {
    let (usurer, (x, y)) = (w.monsters(run).usurer, position(w, run, who));
    usurer.x.abs_diff(x) + usurer.y.abs_diff(y)
}

#[test]
fn the_usurer_stays_in_while_every_debt_is_under_the_line() {
    let (w, host, run) = before_the_call(LOAN, gate(RoomSize::Squad));
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    let monsters = w.monsters(run);
    // The largest loan with all its interest is still short of the line.
    let debt = state.debt(&player, &monsters, w.slot());
    assert!(debt * 100 < state.carried(&player, &monsters) * LIQUIDATION_PERCENT);
    assert_eq!((monsters.collected[0], monsters.usurer.prey), (0, None));
}

#[test]
fn a_debt_at_the_line_is_settled_out_of_what_they_carry() {
    let (mut w, host, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    let carried = state.carried(&player, &w.monsters(run));
    w.ticks(run, 1);

    // The call doubled it past the line. He takes it, and the rest is theirs.
    let monsters = w.monsters(run);
    let debt = monsters.collected[0];
    assert!(debt * 100 >= carried * LIQUIDATION_PERCENT && debt < carried);
    assert_eq!(state.carried(&player, &monsters), carried - debt);
    assert!(!monsters.is_dead(0));
    // Paid is paid: nothing is left to double at the next call.
    assert_eq!(state.debt(&player, &monsters, state.ends_at_slot), 0);
}

#[test]
fn he_never_takes_more_than_the_share_at_the_line() {
    let (mut w, host, run) = before_the_call(LOAN, gate(RoomSize::Squad));
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    let carried = state.carried(&player, &w.monsters(run));
    // The call throws the largest loan far past all they carry.
    assert!(2 * state.debt(&player, &w.monsters(run), w.slot()) > carried);
    w.ticks(run, 1);

    let monsters = w.monsters(run);
    let most = carried * LIQUIDATION_PERCENT / 100;
    assert_eq!(monsters.collected[0], most);
    assert_eq!(state.carried(&player, &monsters), carried - most);
    // The rest of the debt is written off.
    assert_eq!(state.debt(&player, &monsters, state.ends_at_slot), 0);
}

#[test]
fn then_he_comes_for_them_from_the_nearest_stall() {
    let (mut w, host, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    w.ticks(run, 1);
    let usurer = w.monsters(run).usurer;
    assert_eq!(usurer.prey, Some(0));
    assert_eq!((usurer.x, usurer.y), first_map(RoomSize::Squad).stalls()[0]);

    // He gloats first, then comes straight on, a step every tick.
    let far = gap(&w, run, &host);
    w.ticks(run, WARNING - 1);
    assert_eq!(gap(&w, run, &host), far);
    w.ticks(run, 1);
    assert_eq!(gap(&w, run, &host), far - 1);
    w.ticks(run, 4 * STEP);
    assert_eq!(gap(&w, run, &host), far - 5);
}

#[test]
fn whoever_he_catches_falls_and_keeps_what_the_debt_left_them() {
    let (mut w, host, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    w.ticks(run, 1);
    let far = gap(&w, run, &host) as u32;
    // The last step he does not need: next to them is close enough.
    w.ticks(run, WARNING + (far - 2) * STEP - 1);
    assert!(!w.monsters(run).is_dead(0));
    w.ticks(run, 1);
    let monsters = w.monsters(run);
    assert!(monsters.is_dead(0));
    assert_eq!(monsters.fell_at[0], monsters.ticks);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).usurer.prey, None);

    // Less than the share of the purse a fallen hero may keep, so all of it.
    let state: Run = w.read(Ephemeral, &run);
    let left = state.carried(&w.player(run, &host), &w.monsters(run));
    assert!(left > 0 && left < PURSE * KEPT_ON_DEATH_PERCENT / 100);
    w.bring_home(run, &[host.pubkey()]);
    let fee_burned = SMALL * LOAN_FEE_PERCENT / 100 * LOAN_FEE_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + left);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - fee_burned);
    assert_eq!(
        w.heller(&vault_address()),
        VAULT + PURSE - left - fee_burned
    );
}

/// Keeps the Usurer where he is, as a hero who runs well would.
fn outrun(w: &mut World, run: Pubkey) {
    w.set_monsters(run, |monsters| monsters.usurer.wait = u8::MAX);
}

#[test]
fn whoever_he_has_not_reached_in_fifteen_seconds_stays_in_the_run() {
    let (mut w, _, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    w.ticks(run, 1);
    outrun(&mut w, run);
    w.ticks(run, WARNING + COLLECTION_TICKS as u32);
    assert_eq!(w.monsters(run).usurer.prey, Some(0));
    w.ticks(run, 1);
    let monsters = w.monsters(run);
    assert_eq!(monsters.usurer.prey, None);
    assert!(monsters.chased[0] && !monsters.is_dead(0));

    // He does not come a second time.
    w.ticks(run, 2 * WARNING);
    assert_eq!(w.monsters(run).usurer.prey, None);
}

#[test]
fn he_goes_after_one_debtor_at_a_time_the_nearest_to_a_stall_first() {
    let mut w = World::new();
    let [a, b] = humans();
    let run = w.play(RoomSize::Duel, &[a.insecure_clone(), b.insecure_clone()]);
    for who in [&a, &b] {
        w.place(run, who, first_map(RoomSize::Duel).stalls()[0]);
        w.borrow(run, who, SMALL).unwrap();
    }
    // The first walks off to the gate. The second stays where they signed.
    // He settles with both in the same moment.
    w.place(run, &a, gate(RoomSize::Duel));
    w.set_monsters(run, |monsters| {
        (monsters.collected[0], monsters.collected[1]) = (1, 1)
    });
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).usurer.prey, Some(1));

    outrun(&mut w, run);
    w.ticks(run, WARNING + COLLECTION_TICKS as u32 + 1);
    assert_eq!(w.monsters(run).usurer.prey, Some(0));
}

#[test]
fn he_gives_up_on_a_debtor_who_has_left() {
    let (mut w, host, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).usurer.prey, Some(0));
    w.spirit_away(run, &host);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).usurer.prey, None);
}

#[test]
fn coins_thrown_in_his_way_hold_him_for_a_moment_and_are_gone() {
    let (mut w, host, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    // Nobody throws coins at a Usurer who is not coming.
    fails_with(w.throw(run, &host), "NotHunted");
    w.ticks(run, WARNING + 1);
    let far = gap(&w, run, &host);
    let state: Run = w.read(Ephemeral, &run);
    let carried = state.carried(&w.player(run, &host), &w.monsters(run));

    w.throw(run, &host).unwrap();
    let thrown = (carried * THROW_PERCENT / 100).max(HELLER);
    let player = w.player(run, &host);
    assert_eq!(player.thrown, thrown);
    assert_eq!(state.carried(&player, &w.monsters(run)), carried - thrown);
    // He stands still for as long as it takes him to pick them up.
    w.ticks(run, STEP - 1 + THROW_HOLD_TICKS as u32);
    assert_eq!(gap(&w, run, &host), far);
    w.ticks(run, 1);
    assert_eq!(gap(&w, run, &host), far - 1);
}

#[test]
fn he_only_stops_for_coins_so_many_times() {
    let (mut w, host, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    w.ticks(run, 1);
    for _ in 0..MAX_THROWS {
        w.throw(run, &host).unwrap();
        w.wait_slots(1);
    }
    assert_eq!(w.monsters(run).usurer.throws, MAX_THROWS);
    fails_with(w.throw(run, &host), "NoMoreThrows");
}

#[test]
fn what_was_thrown_goes_to_the_vault() {
    let (mut w, host, run) = before_the_call(SMALL, gate(RoomSize::Squad));
    w.ticks(run, 1);
    w.throw(run, &host).unwrap();
    let state: Run = w.read(Ephemeral, &run);
    let left = state.carried(&w.player(run, &host), &w.monsters(run));
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);

    let fee_burned = SMALL * LOAN_FEE_PERCENT / 100 * LOAN_FEE_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + left);
    assert_eq!(
        w.heller(&vault_address()),
        VAULT + PURSE - left - fee_burned
    );
}

#[test]
fn nobody_throws_another_heros_coins() {
    let mut w = World::new();
    let [a, b] = humans();
    let run = w.play(RoomSize::Duel, &[a.insecure_clone(), b.insecure_clone()]);
    w.place(run, &a, first_map(RoomSize::Duel).stalls()[0]);
    w.borrow(run, &a, LOAN).unwrap();
    w.set_monsters(run, |monsters| monsters.collected[0] = 1);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).usurer.prey, Some(0));

    // He is after the first hero. The second cannot spend their coins for them.
    let throw = instruction(
        accounts::ThrowCoins {
            session: b.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &a.pubkey()),
        },
        ix::ThrowCoins {},
    );
    fails_with(w.send_to(Ephemeral, throw, &[&b]), "ConstraintHasOne");
}
