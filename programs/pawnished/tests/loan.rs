mod common;

use {
    common::*,
    pawnished::{
        accounts, instruction as ix, CALL_IN_PERCENT, DEATH_BURN_PERCENT, INTEREST_BPS_PER_SECOND,
        KEPT_ON_DEATH_PERCENT, LOAN_FEE_BURN_PERCENT, LOAN_FEE_PERCENT, LOAN_PURSES,
        SLIME_DROP_PERCENT, SLOTS_PER_SECOND, TICK_SLOTS, TOLL_BURN_PERCENT,
    },
};

const LOAN: u64 = LOAN_PURSES * PURSE;
const FEE: u64 = LOAN * LOAN_FEE_PERCENT / 100;
const FEE_BURNED: u64 = FEE * LOAN_FEE_BURN_PERCENT / 100;

/// What a loan has grown to after this many slots.
fn debt(loan: u64, slots: u64) -> u64 {
    loan + loan * slots * INTEREST_BPS_PER_SECOND / (10_000 * SLOTS_PER_SECOND)
}

/// What a fallen hero owes: the debt as it stood at the tick they fell
/// in, or when the gate opened if that came first.
fn debt_of_the_fallen(run: &Run, player: &PlayerState, fell_at: u32) -> u64 {
    let fell_at_slot = run.began_at_slot() + fell_at as u64 * TICK_SLOTS;
    let until = fell_at_slot.min(run.gate_opens_at_slot());
    debt(player.borrowed, until - player.borrowed_at_slot)
}

fn stall() -> (u8, u8) {
    first_map(RoomSize::Squad).stalls()[0]
}

/// One hero alone on the squad map, standing in front of the Usurer's stall.
fn at_the_stall() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, stall());
    (w, host, run)
}

/// The same hero with the largest loan, back where the nearest slime is.
fn in_debt_among_slimes() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    walk_to(&mut w, run, &host, (8, 3));
    (w, host, run)
}

#[test]
fn the_usurer_only_deals_at_his_stall() {
    let (mut w, host, run) = alone();
    fails_with(w.borrow(run, &host, LOAN), "NoStall");

    let (x, y) = stall();
    walk_to(&mut w, run, &host, (x + 2, y));
    fails_with(w.borrow(run, &host, LOAN), "NoStall");
    // One step away from the tile in front of it is close enough.
    step(&mut w, run, &host, Direction::Left);
    w.borrow(run, &host, LOAN).unwrap();

    let player = w.player(run, &host);
    assert_eq!(player.borrowed, LOAN);
    assert_eq!(player.borrowed_at_slot, w.slot());
}

#[test]
fn a_loan_is_at_most_twice_the_purse_and_there_is_only_one() {
    let (mut w, host, run) = at_the_stall();
    fails_with(w.borrow(run, &host, 0), "BadLoan");
    fails_with(w.borrow(run, &host, LOAN + 1), "BadLoan");
    w.borrow(run, &host, PURSE).unwrap();
    fails_with(w.borrow(run, &host, PURSE), "InDebt");
    assert_eq!(w.player(run, &host).borrowed, PURSE);
}

#[test]
fn nobody_borrows_for_someone_else_or_after_the_run() {
    let (mut w, host, run) = at_the_stall();
    let stranger = Keypair::new();
    let mut forged = instruction(
        accounts::Borrow {
            session: stranger.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        ix::Borrow { amount: LOAN },
    );
    assert!(w.send_to(Ephemeral, forged.clone(), &[&stranger]).is_err());
    // The same with the host named but not signing.
    forged.accounts[0] = AccountMeta::new_readonly(host.pubkey(), false);
    forged
        .accounts
        .push(AccountMeta::new(stranger.pubkey(), true));
    assert!(w.send_to(Ephemeral, forged, &[&stranger]).is_err());

    w.run_out(run);
    fails_with(w.borrow(run, &host, LOAN), "NotRunning");
    assert_eq!(w.player(run, &host).borrowed, 0);
}

#[test]
fn the_usurer_stops_lending_when_the_gate_opens() {
    let (mut w, host, run) = at_the_stall();
    let state: Run = w.read(Ephemeral, &run);
    // 30% into a five-minute run.
    assert_eq!(
        state.gate_opens_at_slot() + 210 * SLOTS_PER_SECOND,
        state.time_up_slot()
    );
    w.svm.warp_to_slot(state.gate_opens_at_slot());
    fails_with(w.borrow(run, &host, LOAN), "StallClosed");

    let (mut w, host, run) = at_the_stall();
    w.svm.warp_to_slot(state.gate_opens_at_slot() - 1);
    w.borrow(run, &host, LOAN).unwrap();
    // One slot of interest, and no more after that.
    let player = w.player(run, &host);
    assert_eq!(
        player.debt_at(state.time_up_slot()),
        debt(LOAN, 1 + 210 * SLOTS_PER_SECOND)
    );
    assert_eq!(
        state.debt(&player, &w.monsters(run), state.gate_opens_at_slot() + 1),
        debt(LOAN, 1)
    );
}

#[test]
fn the_fallen_do_not_borrow() {
    let (mut w, host, run) = alone();
    fall(&mut w, run, &host);
    fails_with(w.borrow(run, &host, LOAN), "Dead");
}

#[test]
fn a_debt_grows_by_the_second() {
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    let player = w.player(run, &host);
    let taken = player.borrowed_at_slot;

    assert_eq!(player.debt_at(taken), LOAN);
    // 0.2% a second: a tenth of the loan after 50 seconds.
    assert_eq!(
        player.debt_at(taken + 50 * SLOTS_PER_SECOND),
        LOAN + LOAN / 10
    );
    assert_eq!(player.debt_at(taken + 777), debt(LOAN, 777));
    // A hero with no loan owes nothing, whenever.
    let (w, other, run) = alone();
    assert_eq!(w.player(run, &other).debt_at(w.slot() + 1_000), 0);
}

#[test]
fn a_debtors_kills_pay_on_the_whole_stake() {
    let (mut w, host, run) = in_debt_among_slimes();
    hunt(&mut w, run, &host, NEAR);
    assert_eq!(
        w.player(run, &host).pouch(),
        (PURSE + LOAN) * SLIME_DROP_PERCENT / 100
    );
}

#[test]
fn a_debtor_pays_the_usurer_and_the_toll_at_the_gate() {
    // A loan small enough to pay back with the toll after a single kill.
    const LOAN: u64 = PURSE / 5;
    const FEE: u64 = LOAN * LOAN_FEE_PERCENT / 100;
    const FEE_BURNED: u64 = FEE * LOAN_FEE_BURN_PERCENT / 100;
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    walk_to(&mut w, run, &host, (8, 3));
    hunt(&mut w, run, &host, NEAR);
    // Shortly before the loans are called in for the first time.
    shield(&mut w, run);
    wait_at_the_gate(&mut w, run, &host, 42);
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    // Interest ran until the gate opened and no longer.
    let owed = debt(LOAN, state.gate_opens_at_slot() - player.borrowed_at_slot);
    assert_eq!(state.debt(&player, &w.monsters(run), w.slot()), owed);
    let toll = w.toll_due(run, &host);
    let sold = state.gate_sale(&player.loot, &w.monsters(run), w.slot());
    w.leave_run(run, &host, 0).unwrap();
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);

    // The hero carried the purse, what the dust fetched and the loan less its fee.
    let home = PURSE + sold + LOAN - FEE - owed - toll;
    let burned = FEE_BURNED + toll * TOLL_BURN_PERCENT / 100;
    // The toll leaves some profit, and the Usurer takes his cut of it.
    let cut = home.saturating_sub(PURSE) * pawnished::CUT_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + home - cut);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
    // Fee, interest, toll and cut are the vault's, less what was burned.
    assert_eq!(
        w.heller(&vault_address()),
        VAULT + PURSE - home + cut - burned
    );
    assert_eq!(w.balance(&escrow_address(&run)), 0);
}

#[test]
fn a_called_in_debt_doubles_and_doubles_again() {
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    let opens = state.gate_opens_at_slot();
    let call = state.room.run_slots() * CALL_IN_PERCENT / 100;
    let owed = debt(LOAN, opens - player.borrowed_at_slot);

    assert_eq!(
        state.debt(&player, &w.monsters(run), opens + call - 1),
        owed
    );
    assert_eq!(
        state.debt(&player, &w.monsters(run), opens + call),
        2 * owed
    );
    assert_eq!(
        state.debt(&player, &w.monsters(run), opens + 2 * call),
        4 * owed
    );
    assert_eq!(
        state.debt(&player, &w.monsters(run), state.ends_at_slot),
        4 * owed
    );
}

#[test]
fn a_debtor_who_cannot_pay_is_not_let_out() {
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    // Shortly before the loans are called in for the first time.
    shield(&mut w, run);
    wait_at_the_gate(&mut w, run, &host, 42);
    // With enough of it thrown away, the debt alone is more than the hero carries.
    let (state, monsters, player) = (w.run(run), w.monsters(run), w.player(run, &host));
    let owed = state.debt(&player, &monsters, w.slot());
    assert!(owed > 0);
    let short = state.carried(&player, &monsters) + 1 - owed;
    w.set_player(run, &host, |player| player.thrown += short);
    fails_with(w.leave_run(run, &host, 0), "CannotPay");
}

#[test]
fn a_debt_over_the_line_is_settled_and_the_rest_walks_out() {
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    // Right after the first call the Usurer has taken what he was owed.
    shield(&mut w, run);
    wait_at_the_gate(&mut w, run, &host, 44);
    w.ticks(run, 1);
    let (state, monsters) = (w.run(run), w.monsters(run));
    let left = state.carried(&w.player(run, &host), &monsters);
    assert!(monsters.collected[0] > 0 && left > 0 && left < PURSE);
    // Nothing was made below, so the Tollkeeper takes nothing of the rest.
    w.catch_up(run);
    w.leave_run(run, &host, left).unwrap();
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);

    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + left);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - FEE_BURNED);
}

#[test]
fn a_fallen_debtor_owes_what_the_debt_was_when_they_fell() {
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    fall(&mut w, run, &host);
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    let fell_at = w.monsters(run).fell_at[0];
    assert!(fell_at > 0);
    // Time goes on after the fall. The debt does not.
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);

    let left = PURSE + LOAN - FEE - debt_of_the_fallen(&state, &player, fell_at);
    let kept = PURSE * KEPT_ON_DEATH_PERCENT / 100;
    assert!(
        left > kept,
        "this debt was meant to leave the kept share whole"
    );
    let burned = FEE_BURNED + (left - kept) * DEATH_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + kept);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
    assert_eq!(w.heller(&vault_address()), VAULT + PURSE - kept - burned);
}

#[test]
fn a_debt_can_eat_into_what_a_fallen_hero_keeps() {
    let (mut w, host, run) = at_the_stall();
    w.borrow(run, &host, LOAN).unwrap();
    // The hero stands there and lets the debt grow, then walks into the slimes.
    w.wait_slots(120 * SLOTS_PER_SECOND);
    w.catch_up(run);
    fall(&mut w, run, &host);
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    let fell_at = w.monsters(run).fell_at[0];
    // By then the gate had long opened, so the debt had stopped growing.
    assert!(fell_at as u64 * TICK_SLOTS > state.room.gate_slots());
    // An imp may have been at their purse by then, and if its fees took
    // the debt to the red line, the Usurer has had his share already.
    let monsters = w.monsters(run);
    let fees = monsters.fees[0];
    let paid = match monsters.collected[0] {
        0 => debt_of_the_fallen(&state, &player, fell_at),
        collected => collected,
    };
    w.bring_home(run, &[host.pubkey()]);

    let left = PURSE + LOAN - FEE - fees - paid;
    assert!(left < PURSE * KEPT_ON_DEATH_PERCENT / 100);
    let burned = FEE_BURNED + fees * pawnished::COLLECTION_FEE_BURN_PERCENT / 100;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + left);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - burned);
}
