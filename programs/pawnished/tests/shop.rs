mod common;

use {
    common::*,
    pawnished::{
        CALM_TICKS, FLASK_POWER, HEART, SHADE_TICKS, SLIME_HEALTH, TOKEN_PERCENT, WARE_CARRY,
        WARE_PERCENT,
    },
    Direction::{Left, Right},
};

const ALL: [Ware; 4] = [Ware::Flask, Ware::Shade, Ware::Writ, Ware::Token];

fn price(ware: Ware) -> u64 {
    PURSE * WARE_PERCENT[ware as usize] / 100
}

/// One hero alone on the squad map, at the Merchant's stall.
fn at_the_stall() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    w.place(run, &host, merchant(RoomSize::Squad));
    (w, host, run)
}

/// The same hero with one of this, back where they came in.
fn carrying(ware: Ware) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = at_the_stall();
    w.buy(run, &host, ware).unwrap();
    w.place(run, &host, (8, 4));
    (w, host, run)
}

#[test]
fn a_ware_costs_a_share_of_the_purse_out_of_what_the_hero_carries() {
    let (mut w, host, run) = at_the_stall();
    let state = w.run(run);
    let before = state.carried(&w.player(run, &host), &w.monsters(run));
    w.buy(run, &host, Ware::Flask).unwrap();

    let player = w.player(run, &host);
    assert_eq!(player.wares, [1, 0, 0, 0]);
    assert_eq!(player.spent, price(Ware::Flask));
    assert_eq!(
        state.carried(&player, &w.monsters(run)),
        before - price(Ware::Flask)
    );
}

#[test]
fn he_only_sells_at_his_stall() {
    let (mut w, host, run) = alone();
    fails_with(w.buy(run, &host, Ware::Flask), "NoMerchant");
}

#[test]
fn a_hero_carries_only_so_many_of_each() {
    for ware in ALL {
        let (mut w, host, run) = at_the_stall();
        // Enough to pay for whatever they like.
        w.set_player(run, &host, |player| player.heller = 10 * PURSE);
        for _ in 0..WARE_CARRY[ware as usize] {
            w.buy(run, &host, ware).unwrap();
        }
        fails_with(w.buy(run, &host, ware), "HandsFull");
    }
}

#[test]
fn nobody_buys_with_what_they_do_not_have() {
    let (mut w, host, run) = at_the_stall();
    w.buy(run, &host, Ware::Writ).unwrap();
    w.buy(run, &host, Ware::Shade).unwrap();
    w.buy(run, &host, Ware::Shade).unwrap();
    w.buy(run, &host, Ware::Token).unwrap();
    // That was 95 of a purse of 100.
    fails_with(w.buy(run, &host, Ware::Flask), "TooDear");
    assert_eq!(w.player(run, &host).wares[Ware::Flask as usize], 0);
}

#[test]
fn a_loan_is_the_usurers_and_buys_nothing() {
    let (mut w, host, run) = at_the_stall();
    w.set_player(run, &host, |player| {
        player.spent = PURSE;
        player.borrowed = PURSE;
        player.borrowed_at_slot = 1;
    });
    fails_with(w.buy(run, &host, Ware::Flask), "TooDear");
}

#[test]
fn what_was_spent_stays_with_the_vault() {
    let (mut w, host, run) = carrying(Ware::Shade);
    // Late, when the toll is one they can still pay.
    wait_at_the_gate(&mut w, run, &host, 90);
    // Nothing was made below, so the Tollkeeper has nothing to take.
    let toll = w.toll_due(run, &host);
    assert_eq!(toll, 0);
    w.leave_run(run, &host, 0).unwrap();
    w.bring_home(run, &[host.pubkey()]);

    let home = PURSE - price(Ware::Shade) - toll;
    assert_eq!(w.pocket(&host.pubkey()), POCKET - PURSE + home);
    assert_eq!(w.balance(&escrow_address(&run)), 0);
}

#[test]
fn a_flask_burns_the_first_monster_in_its_way_and_singes_what_stands_around() {
    let (mut w, host, run) = carrying(Ware::Flask);
    w.set_monsters(run, |monsters| {
        // One in the way and one beside that one, both too tough to die of it.
        for (slime, at) in [(NEAR, (5, 4)), (NEAR + 1, (5, 5))] {
            let slime = &mut monsters.list[slime];
            (slime.x, slime.y, slime.health) = (at.0, at.1, SLIME_HEALTH + FLASK_POWER);
        }
    });
    let number = ready(&mut w, run, &host);
    w.use_ware(run, &host, Ware::Flask, Left, number).unwrap();

    let list = w.monsters(run).list;
    assert_eq!(list[NEAR].health, SLIME_HEALTH);
    assert_eq!(list[NEAR + 1].health, SLIME_HEALTH + FLASK_POWER - 1);
    assert_eq!(w.player(run, &host).wares[Ware::Flask as usize], 0);

    let number = ready(&mut w, run, &host);
    let empty = w.use_ware(run, &host, Ware::Flask, Left, number);
    fails_with(empty, "NoWare");
}

#[test]
fn nothing_notices_a_hero_in_the_shade_until_it_lifts() {
    let (mut w, host, run) = carrying(Ware::Shade);
    w.ticks(run, CALM_TICKS);
    let lair = slime(&w, run, NEAR);
    w.place(run, &host, (lair.0 + 2, lair.1 - 1));
    let number = ready(&mut w, run, &host);
    w.use_ware(run, &host, Ware::Shade, Right, number).unwrap();
    w.catch_up(run);
    w.ticks(run, SHADE_TICKS - 3);
    assert_eq!(slime(&w, run, NEAR), lair);
    w.ticks(run, 5);
    assert_ne!(slime(&w, run, NEAR), lair);
}

#[test]
fn a_swing_ends_the_shade() {
    let (mut w, host, run) = slime_at_their_feet();
    w.set_player(run, &host, |player| player.wares[Ware::Shade as usize] = 1);
    let number = ready(&mut w, run, &host);
    w.use_ware(run, &host, Ware::Shade, Right, number).unwrap();
    assert!(w.monsters(run).shaded_until[0] > 0);
    hunt(&mut w, run, &host, NEAR);
    assert_eq!(w.monsters(run).shaded_until[0], 0);
}

#[test]
fn a_writ_and_a_token_are_carried_and_not_used() {
    let (mut w, host, run) = carrying(Ware::Token);
    let number = ready(&mut w, run, &host);
    let used = w.use_ware(run, &host, Ware::Token, Left, number);
    fails_with(used, "NotUsed");
}

#[test]
fn a_writ_leaves_a_heart_of_the_blow_that_would_fell_its_bearer_and_burns_up() {
    let (mut w, host, run) = carrying(Ware::Writ);
    assert!(w.monsters(run).writs[0]);
    w.set_monsters(run, |monsters| monsters.damage[0] = monsters.health[0] - 1);
    w.ticks(run, CALM_TICKS);
    let lair = slime(&w, run, NEAR);
    w.place(run, &host, (lair.0 + 1, lair.1));
    for _ in 0..40 {
        if !w.monsters(run).writs[0] {
            break;
        }
        w.ticks(run, 1);
    }

    let monsters = w.monsters(run);
    assert!(!monsters.writs[0] && !monsters.is_dead(0));
    assert_eq!(monsters.damage[0], monsters.health[0] - HEART);
    assert_eq!(monsters.fell_at[0], 0);
    // The next one fells them like anyone.
    fall(&mut w, run, &host);
}

#[test]
fn the_token_takes_a_fifth_off_the_toll() {
    let (mut w, host, run) = carrying(Ware::Token);
    wait_at_the_gate(&mut w, run, &host, 50);
    // With winnings enough for a whole toll, so that the fifth off shows.
    w.set_player(run, &host, |player| player.heller = 2 * PURSE);
    let (state, slot) = (w.run(run), w.slot());
    let toll = state.toll(slot) * (100 - TOKEN_PERCENT) / 100;
    assert_eq!(w.toll_due(run, &host), toll);

    let home = state.carried(&w.player(run, &host), &w.monsters(run)) - toll;
    fails_with(w.leave_run(run, &host, home + 1), "WorseDeal");
    w.leave_run(run, &host, home).unwrap();
}
