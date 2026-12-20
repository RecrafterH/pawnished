mod common;

use {
    common::*,
    pawnished::{
        CUT_PERCENT, KEPT_ON_DEATH_PERCENT, KILLER_PERCENT, KILL_BURN_PERCENT, LOAN_PURSES,
        PLAYER_HIT, REEL_SPARED_TICKS, REEL_TICKS, SLIME_SIGHT, TOLL_BURN_PERCENT,
    },
};

const KEPT: u64 = PURSE * KEPT_ON_DEATH_PERCENT / 100;

/// Two heroes in a duel, put where no slime can see them: the first on the
/// left, the second on the tile to their right.
fn face_to_face() -> (World, [Keypair; 2], Pubkey) {
    let mut w = World::new();
    let pair: [Keypair; 2] = humans();
    let run = w.play(RoomSize::Duel, &pair);
    let map = first_map(RoomSize::Duel);
    let monsters = w.monsters(run);
    let quiet = |(x, y): (u8, u8)| {
        let mut slimes = monsters.list.iter().filter(|m| m.health > 0);
        !map.is_wall(x, y) && slimes.all(|m| m.x.abs_diff(x) + m.y.abs_diff(y) > SLIME_SIGHT + 1)
    };
    let left = (1..u8::MAX)
        .flat_map(|y| (1..u8::MAX).map(move |x| (x, y)))
        .find(|&(x, y)| quiet((x, y)) && quiet((x + 1, y)))
        .unwrap();
    w.place(run, &pair[0], left);
    w.place(run, &pair[1], (left.0 + 1, left.1));
    (w, pair, run)
}

/// The first hero strikes the second until they fall.
fn strike_down(w: &mut World, run: Pubkey, [a, b]: &[Keypair; 2]) {
    let seat = w.player(run, b).seat;
    while !w.monsters(run).is_dead(seat) {
        swing(w, run, a, Direction::Right).unwrap();
    }
}

#[test]
fn a_blow_costs_another_hero_health() {
    let (mut w, [a, b], run) = face_to_face();
    swing(&mut w, run, &a, Direction::Right).unwrap();
    let monsters = w.monsters(run);
    assert_eq!(monsters.damage, [0, PLAYER_HIT, 0, 0, 0, 0, 0, 0]);
    assert!(!monsters.is_dead(1));
    assert_eq!(w.player(run, &a).heller, 0);

    // It is answered in kind once the struck hero has their feet again,
    // and a swing at nobody still misses.
    w.ticks(run, REEL_TICKS);
    swing(&mut w, run, &b, Direction::Left).unwrap();
    assert_eq!(w.monsters(run).damage[0], PLAYER_HIT);
    w.ticks(run, REEL_TICKS);
    fails_with(swing(&mut w, run, &a, Direction::Left), "Missed");
}

#[test]
fn whoever_strikes_a_hero_down_takes_most_of_what_they_lose() {
    let (mut w, pair, run) = face_to_face();
    strike_down(&mut w, run, &pair);
    let [a, b] = &pair;
    let monsters = w.monsters(run);
    assert_eq!(
        monsters.damage[1],
        GUEST_HEALTH.div_ceil(PLAYER_HIT) * PLAYER_HIT
    );
    assert_eq!(monsters.slain_by[1], Some(0));
    assert!(monsters.fell_at[1] > 0);
    let lost = PURSE - KEPT;
    let spoils = lost * KILLER_PERCENT / 100;
    assert_eq!(w.player(run, a).heller, spoils);

    // Neither the fallen nor a blow at them counts any more.
    fails_with(swing(&mut w, run, b, Direction::Left), "Dead");
    fails_with(swing(&mut w, run, a, Direction::Right), "Missed");

    // The winner walks out late, when the toll is low, and takes the spoils home.
    let state: Run = w.read(Ephemeral, &run);
    w.svm.warp_to_slot(state.time_up_slot());
    w.spirit_away(run, a);
    let toll = state.toll(w.slot());
    let supply = w.supply();
    w.bring_home(run, &[a.pubkey(), b.pubkey()]);
    assert_eq!(w.pocket(&b.pubkey()), POCKET - PURSE + KEPT);
    // The Usurer takes his cut of what the winner made, toward their contract.
    let cut = (spoils - toll) * CUT_PERCENT / 100;
    assert_eq!(w.pocket(&a.pubkey()), POCKET + spoils - toll - cut);
    let contract: Contract = w.read(Base, &contract_address(&a.pubkey(), Hero::Garrick));
    assert_eq!(contract.repaid, cut);
    let burned = lost * KILL_BURN_PERCENT / 100 + toll * TOLL_BURN_PERCENT / 100;
    assert_eq!(w.supply(), supply - burned);
    assert_eq!(w.heller(&escrow_address(&run)), 0);
}

#[test]
fn spoils_are_lost_again_with_the_hero_who_took_them() {
    let (mut w, pair, run) = face_to_face();
    strike_down(&mut w, run, &pair);
    let [a, b] = &pair;
    let spoils = w.player(run, a).heller;
    let supply = w.supply();
    let vault = w.heller(&vault_address());
    let lent = w.run(run).drop_budget();

    // Still inside when time is up: the purse's share is all that comes back.
    w.run_out(run);
    w.bring_home(run, &[a.pubkey(), b.pubkey()]);
    assert_eq!(w.pocket(&a.pubkey()), POCKET - PURSE + KEPT);
    let burned = (PURSE - KEPT) * KILL_BURN_PERCENT / 100
        + (PURSE + spoils - KEPT) * pawnished::DEATH_BURN_PERCENT / 100;
    assert_eq!(w.supply(), supply - burned);
    // What neither took home nor burned is the vault's, on top of what it
    // lent the run for its drops: nobody killed a monster or opened a chest.
    let back = w.heller(&vault_address()) - vault;
    assert_eq!(back - 2 * (PURSE - KEPT) + burned, lent);
}

#[test]
fn the_usurer_is_paid_before_the_killer() {
    let (mut w, pair, run) = face_to_face();
    let [a, b] = &pair;
    // The second hero borrows all they can, then goes back to be struck down.
    let stood = position(&w, run, b);
    w.place(run, b, first_map(RoomSize::Duel).stalls()[0]);
    w.borrow(run, b, LOAN_PURSES * PURSE).unwrap();
    w.place(run, b, stood);
    strike_down(&mut w, run, &pair);

    let (state, debtor): (Run, _) = (w.read(Ephemeral, &run), w.player(run, b));
    let fell_at = state.slot_of_tick(w.monsters(run).fell_at[1]);
    let left =
        state.carried(&debtor, &w.monsters(run)) - state.debt(&debtor, &w.monsters(run), fell_at);
    let spoils = w.player(run, a).heller;
    assert_eq!(spoils, (left - KEPT) * KILLER_PERCENT / 100);
    // None of the loan is among it: his fee and interest make a debtor worth
    // less than a hero who owes nothing.
    assert!(spoils < (PURSE - KEPT) * KILLER_PERCENT / 100);
    // The death is dated by the clock.
    assert_eq!(w.monsters(run).fell_at[1], state.ticks_at(w.slot()));

    w.run_out(run);
    w.bring_home(run, &[a.pubkey(), b.pubkey()]);
    assert_eq!(w.pocket(&b.pubkey()), POCKET - PURSE + KEPT);
}

#[test]
fn what_a_debtor_won_is_not_for_the_killer() {
    let (mut w, pair, run) = face_to_face();
    let [a, b] = &pair;
    let stood = position(&w, run, b);
    w.place(run, b, first_map(RoomSize::Duel).stalls()[0]);
    w.borrow(run, b, LOAN_PURSES * PURSE).unwrap();
    // With the loan a slime leaves three times the dust. The debtor kills
    // one and sells.
    let (x, y) = slime(&w, run, 0);
    w.place(run, b, (x - 1, y));
    hunt(&mut w, run, b, 0);
    assert_eq!(
        w.player(run, b).pouch(),
        3 * PURSE * pawnished::SLIME_DROP_PERCENT / 100
    );
    w.place(run, b, merchant(RoomSize::Duel));
    w.sell(run, b, 0).unwrap();
    assert!(w.player(run, b).heller > 0);

    w.place(run, b, stood);
    strike_down(&mut w, run, &pair);
    // The killer gets what a bare purse would have paid, and none of the winnings.
    assert_eq!(
        w.player(run, a).heller,
        (PURSE - KEPT) * KILLER_PERCENT / 100
    );
}

#[test]
fn nobody_strikes_a_hero_who_has_left() {
    let (mut w, [a, b], run) = face_to_face();
    w.spirit_away(run, &b);
    fails_with(swing(&mut w, run, &a, Direction::Right), "Missed");
    assert_eq!(w.monsters(run).damage[1], 0);
}

#[test]
fn a_struck_hero_reels_and_cannot_swing_but_can_walk() {
    let (mut w, [a, b], run) = face_to_face();
    swing(&mut w, run, &a, Direction::Right).unwrap();
    fails_with(swing(&mut w, run, &b, Direction::Left), "Reeling");
    // Their legs are their own: they step out, and back in.
    let stood = position(&w, run, &b);
    step(&mut w, run, &b, Direction::Right);
    assert_ne!(position(&w, run, &b), stood);
    step(&mut w, run, &b, Direction::Left);

    w.ticks(run, REEL_TICKS);
    swing(&mut w, run, &b, Direction::Left).unwrap();
    // And the blow they answer with leaves the other reeling.
    fails_with(swing(&mut w, run, &a, Direction::Right), "Reeling");
}

#[test]
fn nobody_reels_twice_in_a_row() {
    let (mut w, [a, _], run) = face_to_face();
    swing(&mut w, run, &a, Direction::Right).unwrap();
    w.ticks(run, REEL_TICKS);
    // The next blow hurts and no more.
    swing(&mut w, run, &a, Direction::Right).unwrap();
    assert_eq!(w.monsters(run).damage[1], 2 * PLAYER_HIT);
    assert!(!w.monsters(run).is_reeling(1));

    w.ticks(run, REEL_SPARED_TICKS);
    swing(&mut w, run, &a, Direction::Right).unwrap();
    assert!(w.monsters(run).is_reeling(1));
}
