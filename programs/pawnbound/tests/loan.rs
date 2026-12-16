mod common;

use {
    common::*,
    pawnbound::{
        accounts, instruction as ix, DEATH_BURN_PERCENT, INTEREST_BPS_PER_SECOND,
        KEPT_ON_DEATH_PERCENT, LOAN_FEE_BURN_PERCENT, LOAN_FEE_PERCENT, LOAN_PURSES,
        SLIME_DROP_PERCENT, SLOTS_PER_SECOND, TICK_SLOTS,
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
    let began = run.ends_at_slot - run.room.run_slots();
    let fell_at_slot = began + fell_at as u64 * TICK_SLOTS;
    let until = fell_at_slot.min(run.gate_opens_at_slot());
    debt(player.borrowed, until - player.borrowed_at_slot)
}

fn stall() -> (u8, u8) {
    Map::of(RoomSize::Squad).stalls()[0]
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
            wallet: stranger.pubkey(),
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
        state.ends_at_slot
    );
    w.svm.warp_to_slot(state.gate_opens_at_slot());
    fails_with(w.borrow(run, &host, LOAN), "StallClosed");

    let (mut w, host, run) = at_the_stall();
    w.svm.warp_to_slot(state.gate_opens_at_slot() - 1);
    w.borrow(run, &host, LOAN).unwrap();
    // One slot of interest, and no more after that.
    let player = w.player(run, &host);
    assert_eq!(state.debt(&player, state.ends_at_slot), debt(LOAN, 1));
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
        w.player(run, &host).heller,
        (PURSE + LOAN) * SLIME_DROP_PERCENT / 100
    );
}

#[test]
fn a_survivor_pays_the_usurer_before_going_home() {
    let (mut w, host, run) = in_debt_among_slimes();
    hunt(&mut w, run, &host, NEAR);
    retreat(&mut w, run, &host);
    w.run_out(run);
    assert!(!w.monsters(run).is_dead(0));
    let (state, player): (Run, _) = (w.read(Ephemeral, &run), w.player(run, &host));
    // Interest ran until the gate opened, not until time was up.
    let owed = debt(LOAN, state.gate_opens_at_slot() - player.borrowed_at_slot);
    assert_eq!(state.debt(&player, state.ends_at_slot), owed);
    w.bring_home(run, &[host.pubkey()]);

    // The hero carried the purse, the drop and the loan less its fee.
    let home = PURSE + player.heller + LOAN - FEE - owed;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + home);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - FEE_BURNED);
    // Fee and interest are the vault's, less the burned half of the fee.
    assert_eq!(
        w.heller(&vault_address()),
        VAULT + PURSE - home - FEE_BURNED
    );
    assert_eq!(w.balance(&escrow_address(&run)), 0);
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
    w.bring_home(run, &[host.pubkey()]);

    let left = PURSE + LOAN - FEE - debt_of_the_fallen(&state, &player, fell_at);
    assert!(left < PURSE * KEPT_ON_DEATH_PERCENT / 100);
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + left);
    assert_eq!(w.supply(), VAULT + FAUCET + POCKET - FEE_BURNED);
}
