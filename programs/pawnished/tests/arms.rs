mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, Spell, MASTER},
        BLADE_A_RUN, BLADE_HIT, BLADE_POWER, BLADE_PRICE, BOLT_HIT, CROSSBOW_A_RUN,
        CROSSBOW_CHARGES, HAMMER_A_RUN, HAMMER_SLOW_PERCENT, HEAVY_BLOW, HELLER, LASH_A_RUN,
        LASH_DUST, LASH_HIT, LASH_PRICE, PIKE_A_RUN, PIKE_CHARGES, PIKE_PUSH, SLAM_HIT,
        SLIME_HEALTH, SLIME_SIGHT, START_SECONDS, STEP_SLOTS,
    },
    Direction::{Left, Right},
};

/// One hero alone on the squad map who brought this arm, and its ticket.
fn armed(arm: Gear) -> (World, Keypair, Pubkey, Pubkey) {
    let mut w = World::new();
    let host = Keypair::new();
    let mint = found(&mut w, &host, arm);
    w.shown = vec![mint];
    let run = w.play(RoomSize::Squad, &[host.insecure_clone()]);
    (w, host, run, mint)
}

/// Puts the slime beside the first spawn this many tiles to the hero's
/// left, too tough to die of one blow.
fn slime_at(w: &mut World, run: Pubkey, gap: u8) {
    w.set_monsters(run, |monsters| {
        let slime = &mut monsters.list[NEAR];
        (slime.x, slime.y, slime.health) = (8 - gap, 4, SLIME_HEALTH + HEAVY_BLOW);
    });
}

fn loose(w: &mut World, run: Pubkey, who: &Keypair, direction: Direction) -> Result<(), String> {
    let number = ready(w, run, who);
    w.use_arm(run, who, direction, number)
}

#[test]
fn an_arm_is_found_whole_and_a_hero_takes_a_part_of_it_into_a_run() {
    let (w, host, run, mint) = armed(Gear::Crossbow);
    let player = w.player(run, &host);
    assert_eq!(player.worn, [Gear::None, Gear::None, Gear::Crossbow]);
    assert_eq!(player.arm_left, CROSSBOW_A_RUN);
    assert_eq!(w.charges(&mint), CROSSBOW_CHARGES - CROSSBOW_A_RUN as u16);
}

#[test]
fn a_bolt_hits_the_first_monster_in_its_way_as_hard_as_a_heavy_blow() {
    let (mut w, host, run, _) = armed(Gear::Crossbow);
    slime_at(&mut w, run, 3);
    loose(&mut w, run, &host, Left).unwrap();
    assert_eq!(w.monsters(run).list[NEAR].health, SLIME_HEALTH);
    assert_eq!(w.player(run, &host).arm_left, CROSSBOW_A_RUN - 1);
}

#[test]
fn a_bolt_that_finds_nothing_is_spent_all_the_same() {
    let (mut w, host, run, _) = armed(Gear::Crossbow);
    loose(&mut w, run, &host, Right).unwrap();
    assert_eq!(w.player(run, &host).arm_left, CROSSBOW_A_RUN - 1);
}

#[test]
fn a_pike_reaches_two_tiles_and_throws_a_monster_back() {
    let (mut w, host, run, _) = armed(Gear::Pike);
    slime_at(&mut w, run, 3);
    loose(&mut w, run, &host, Left).unwrap();
    // Three tiles off is out of its reach.
    assert_eq!(w.monsters(run).list[NEAR].health, SLIME_HEALTH + HEAVY_BLOW);

    slime_at(&mut w, run, 2);
    loose(&mut w, run, &host, Left).unwrap();
    let slime = w.monsters(run).list[NEAR];
    assert_eq!(slime.health, SLIME_HEALTH + HEAVY_BLOW - 1);
    assert_eq!((slime.x, slime.y), (6 - PIKE_PUSH, 4));
    assert_eq!(w.player(run, &host).arm_left, PIKE_A_RUN - 2);
}

#[test]
fn an_arm_is_empty_for_the_run_once_its_part_is_used() {
    let (mut w, host, run, _) = armed(Gear::Crossbow);
    for _ in 0..CROSSBOW_A_RUN {
        loose(&mut w, run, &host, Right).unwrap();
    }
    fails_with(loose(&mut w, run, &host, Right), "NoArm");
}

#[test]
fn nobody_looses_a_bolt_without_an_arm() {
    let (mut w, host, run) = alone();
    fails_with(loose(&mut w, run, &host, Left), "NoArm");
}

#[test]
fn a_bolt_takes_half_a_heart_off_another_hero_and_a_shield_stops_it() {
    let mut w = World::new();
    let pair: [Keypair; 2] = humans();
    let run = w.play(RoomSize::Duel, &pair);
    let map = first_map(RoomSize::Duel);
    let monsters = w.monsters(run);
    let quiet = |(x, y): (u8, u8)| {
        let mut slimes = monsters.list.iter().filter(|m| m.health > 0);
        !map.is_wall(x, y) && slimes.all(|m| m.x.abs_diff(x) + m.y.abs_diff(y) > SLIME_SIGHT + 1)
    };
    // Three free tiles in a row: the bolt flies over the one between them.
    let left = (1..u8::MAX)
        .flat_map(|y| (1..u8::MAX - 2).map(move |x| (x, y)))
        .find(|&(x, y)| (0..3).all(|i| quiet((x + i, y))))
        .unwrap();
    let [a, b] = &pair;
    w.place(run, a, left);
    w.place(run, b, (left.0 + 2, left.1));
    w.set_player(run, a, |player| {
        player.worn[2] = Gear::Crossbow;
        player.arm_left = 2;
    });
    let seat = w.player(run, b).seat as usize;

    loose(&mut w, run, a, Right).unwrap();
    assert_eq!(w.monsters(run).damage[seat], BOLT_HIT);

    w.set_player(run, b, |player| player.hero = Hero::Garrick);
    let number = ready(&mut w, run, b);
    w.use_ability(run, b, Left, number).unwrap();
    loose(&mut w, run, a, Right).unwrap();
    assert_eq!(w.monsters(run).damage[seat], BOLT_HIT);
}

#[test]
fn an_arm_wears_out_over_its_runs_and_is_a_keepsake_after() {
    let mut w = World::new();
    let host = Keypair::new();
    let mint = found(&mut w, &host, Gear::Pike);
    let mut left = PIKE_CHARGES;
    while left > 0 {
        w.shown = vec![mint];
        let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
        let took = w.player(run, &host).arm_left as u16;
        assert_eq!(took, left.min(PIKE_A_RUN as u16));
        left -= took;
        assert_eq!(w.charges(&mint), left);
        w.spirit_away(run, &host);
        w.run_out(run);
        w.bring_home(run, &[host.pubkey()]);
    }
    w.shown = vec![mint];
    fails_with(w.create(&host, RoomSize::Solo, PURSE).map(|_| ()), "NoArm");
}

#[test]
fn nobody_brings_two_arms() {
    let mut w = World::new();
    let host = Keypair::new();
    let crossbow = found(&mut w, &host, Gear::Crossbow);
    let pike = found(&mut w, &host, Gear::Pike);
    w.shown = vec![crossbow, pike];
    fails_with(
        w.create(&host, RoomSize::Solo, PURSE).map(|_| ()),
        "NotYours",
    );
    assert_eq!(w.charges(&crossbow), CROSSBOW_CHARGES);
    assert_eq!(w.charges(&pike), PIKE_CHARGES);
}

#[test]
fn whoever_leaves_the_lobby_puts_the_charges_back() {
    let mut w = World::new();
    let host = Keypair::new();
    let mint = found(&mut w, &host, Gear::Crossbow);
    w.shown = vec![mint];
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    assert_eq!(w.charges(&mint), CROSSBOW_CHARGES - CROSSBOW_A_RUN as u16);

    // Not without naming the arm.
    let team = w.team.pubkey();
    fails_with(w.leave(run, &host, team), "NotYours");
    w.leave_armed(run, &host, &mint).unwrap();
    assert_eq!(w.charges(&mint), CROSSBOW_CHARGES);
}

/// A duel the host brought this arm to, called off because the guest never
/// reached the rollup, with everyone back on Solana.
fn called_off(arm: Gear) -> (World, Keypair, Keypair, Pubkey, Pubkey) {
    let mut w = World::new();
    let [host, guest] = humans();
    let mint = found(&mut w, &host, arm);
    w.wait_seconds(1_000);
    w.shown = vec![mint];
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.shown = vec![];
    w.join(run, &guest).unwrap();
    w.wait_seconds(10);
    w.start(run, &host).unwrap();
    w.delegate(run, player_address(&run, &host.pubkey()))
        .unwrap();
    w.wait_seconds(START_SECONDS);
    w.settle(run).unwrap();
    w.settle_player(run, &host.pubkey()).unwrap();
    (w, host, guest, run, mint)
}

#[test]
fn a_run_that_never_began_gives_the_charges_back() {
    let (mut w, host, guest, run, mint) = called_off(Gear::Crossbow);
    assert_eq!(w.charges(&mint), CROSSBOW_CHARGES - CROSSBOW_A_RUN as u16);

    // Not for someone who came without it: their payout leaves it alone.
    w.close_armed(run, &guest.pubkey(), &mint).unwrap();
    assert_eq!(w.charges(&mint), CROSSBOW_CHARGES - CROSSBOW_A_RUN as u16);
    w.close_armed(run, &host.pubkey(), &mint).unwrap();
    assert_eq!(w.charges(&mint), CROSSBOW_CHARGES);
}

#[test]
fn a_payout_that_names_no_arm_still_pays() {
    let (mut w, host, _, run, mint) = called_off(Gear::Pike);
    let team = w.team.pubkey();
    w.close(run, &host.pubkey(), team).unwrap();
    assert_eq!(w.charges(&mint), PIKE_CHARGES - PIKE_A_RUN as u16);
}

#[test]
fn an_arm_found_in_a_chest_is_in_the_hand_at_once() {
    let (mut w, host, run) = alone();
    w.set_monsters(run, |monsters| {
        monsters.find = Gear::Crossbow;
        monsters.opened_before = 0;
    });
    walk_to(&mut w, run, &host, (1, 2));
    let number = ready(&mut w, run, &host);
    w.open_chest(run, &host, number).unwrap();
    w.wait_slots(pawnished::CHEST_SLOTS);
    w.loot_chest(run, &host).unwrap();
    let player = w.player(run, &host);
    assert_eq!(
        (player.find, player.worn[2]),
        (Gear::Crossbow, Gear::Crossbow)
    );
    assert_eq!(player.arm_left, CROSSBOW_A_RUN);
}

#[test]
fn a_crack_of_the_lash_drags_a_monster_in_and_shakes_dust_out_of_it() {
    let (mut w, host, run, _) = armed(Gear::Lash);
    slime_at(&mut w, run, 3);
    let pool = w.monsters(run).loot_left;
    loose(&mut w, run, &host, Left).unwrap();
    let slime = w.monsters(run).list[NEAR];
    assert_eq!(slime.health, SLIME_HEALTH + HEAVY_BLOW - 1);
    assert_eq!((slime.x, slime.y), (6, 4));
    let player = w.player(run, &host);
    assert_eq!(player.pouch(), LASH_DUST);
    // The dust comes out of what the run's monsters had to give.
    assert_eq!(w.monsters(run).loot_left, pool - LASH_DUST);
    assert_eq!(player.arm_left, LASH_A_RUN - 1);
}

#[test]
fn every_crack_goes_on_the_debt_even_of_a_hero_who_never_borrowed() {
    let (mut w, host, run, _) = armed(Gear::Lash);
    // One that finds nothing costs the same.
    loose(&mut w, run, &host, Right).unwrap();
    slime_at(&mut w, run, 2);
    loose(&mut w, run, &host, Left).unwrap();
    let player = w.player(run, &host);
    assert_eq!(player.charged, 2 * LASH_PRICE);
    assert_eq!(player.pouch(), LASH_DUST);
    let owed = w.run(run).debt(&player, &w.monsters(run), w.slot());
    assert_eq!(owed, 2 * LASH_PRICE);
}

#[test]
fn the_lash_takes_half_a_heart_off_a_hero_three_tiles_away() {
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
        .flat_map(|y| (1..u8::MAX - 3).map(move |x| (x, y)))
        .find(|&(x, y)| (0..4).all(|i| quiet((x + i, y))))
        .unwrap();
    let [a, b] = &pair;
    w.place(run, a, left);
    w.place(run, b, (left.0 + 3, left.1));
    w.set_player(run, a, |player| {
        player.worn[2] = Gear::Lash;
        player.arm_left = 1;
    });
    loose(&mut w, run, a, Right).unwrap();
    let seat = w.player(run, b).seat as usize;
    assert_eq!(w.monsters(run).damage[seat], LASH_HIT);
    // A hero is not dragged anywhere.
    assert_eq!(position(&w, run, b), (left.0 + 3, left.1));
}

#[test]
fn the_brimstone_blade_rides_on_the_heros_own_blows_and_each_goes_on_the_debt() {
    let (mut w, host, run, _) = armed(Gear::Blade);
    assert_eq!(w.player(run, &host).arm_left, BLADE_A_RUN);
    // A swing at nothing fails as ever, and costs nothing.
    fails_with(swing(&mut w, run, &host, Right), "Missed");
    assert_eq!(w.player(run, &host).charged, 0);

    slime_at(&mut w, run, 1);
    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(
        w.monsters(run).list[NEAR].health,
        SLIME_HEALTH + HEAVY_BLOW - 1 - BLADE_POWER
    );
    let player = w.player(run, &host);
    assert_eq!(player.arm_left, BLADE_A_RUN - 1);
    assert_eq!(player.charged, BLADE_PRICE);
    // It is no arm to loose by itself.
    fails_with(loose(&mut w, run, &host, Left), "RidesAlong");
}

#[test]
fn a_blade_with_no_blow_left_is_a_plain_weapon_again() {
    let (mut w, host, run, _) = armed(Gear::Blade);
    w.set_player(run, &host, |player| player.arm_left = 0);
    slime_at(&mut w, run, 1);
    swing(&mut w, run, &host, Left).unwrap();
    assert_eq!(
        w.monsters(run).list[NEAR].health,
        SLIME_HEALTH + HEAVY_BLOW - 1
    );
    assert_eq!(w.player(run, &host).charged, 0);
}

#[test]
fn the_blade_cuts_a_hero_half_a_heart_deeper() {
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
        .flat_map(|y| (1..u8::MAX - 1).map(move |x| (x, y)))
        .find(|&(x, y)| quiet((x, y)) && quiet((x + 1, y)))
        .unwrap();
    let [a, b] = &pair;
    w.place(run, a, left);
    w.place(run, b, (left.0 + 1, left.1));
    w.set_player(run, a, |player| {
        player.worn[2] = Gear::Blade;
        player.arm_left = 1;
    });
    let plain = w.player(run, a).hero.player_hit();
    swing(&mut w, run, a, Right).unwrap();
    let seat = w.player(run, b).seat as usize;
    assert_eq!(w.monsters(run).damage[seat], plain + BLADE_HIT);
}

#[test]
fn the_hammer_slams_what_stands_around_back_and_holds_it() {
    let (mut w, host, run, _) = armed(Gear::Hammer);
    assert_eq!(w.player(run, &host).arm_left, HAMMER_A_RUN);
    slime_at(&mut w, run, 1);
    // One more at the hero's shoulder, up and to the right.
    w.set_monsters(run, |monsters| {
        monsters.list[NEAR + 1] = Monster {
            x: 9,
            y: 3,
            ..monsters.list[NEAR]
        };
    });
    loose(&mut w, run, &host, Right).unwrap();
    let list = w.monsters(run).list;
    for (slime, to) in [(list[NEAR], (6, 4)), (list[NEAR + 1], (10, 3))] {
        assert_eq!(slime.health, SLIME_HEALTH + HEAVY_BLOW - 1);
        assert_eq!((slime.x, slime.y), to);
        assert_eq!(slime.spell, Spell::Held);
    }
    assert_eq!(w.player(run, &host).arm_left, HAMMER_A_RUN - 1);
}

#[test]
fn what_a_slam_fells_leaves_its_dust_twice() {
    let (mut w, host, run, _) = armed(Gear::Hammer);
    w.set_monsters(run, |monsters| {
        let slime = &mut monsters.list[NEAR];
        (slime.x, slime.y, slime.health) = (7, 4, 1);
    });
    loose(&mut w, run, &host, Right).unwrap();
    let once = w.run(run).slime_drop(0);
    let dust = w.player(run, &host).pouch();
    assert!(dust > once && dust <= 2 * once, "{dust} of {once}");
}

#[test]
fn a_slam_takes_half_a_heart_off_a_hero_who_stands_close() {
    let mut w = World::new();
    let pair: [Keypair; 2] = humans();
    let run = w.play(RoomSize::Duel, &pair);
    let [a, b] = &pair;
    let at = position(&w, run, a);
    w.place(run, b, (at.0 + 1, at.1));
    w.set_player(run, a, |player| {
        player.worn[2] = Gear::Hammer;
        player.arm_left = 1;
    });
    loose(&mut w, run, a, Left).unwrap();
    let seat = w.player(run, b).seat as usize;
    assert_eq!(w.monsters(run).damage[seat], SLAM_HIT);
}

#[test]
fn the_hammer_is_heavy_in_the_hand_while_a_slam_is_left() {
    let (mut w, host, run, _) = armed(Gear::Hammer);
    let cost = |w: &mut World| {
        let number = ready(w, run, &host);
        let at = w.slot();
        let way = if position(w, run, &host).0 > 8 {
            Left
        } else {
            Right
        };
        w.step(run, &host, way, number).unwrap();
        w.player(run, &host).next_action_slot - at
    };
    assert_eq!(cost(&mut w), STEP_SLOTS * (100 + HAMMER_SLOW_PERCENT) / 100);
    w.set_player(run, &host, |player| player.arm_left = 0);
    assert_eq!(cost(&mut w), STEP_SLOTS);
}

#[test]
fn a_master_leaves_what_the_draw_gave_him_and_an_arm_goes_into_a_free_hand() {
    for (leaves, in_hand, left) in [
        (Gear::Hammer, Gear::Hammer, HAMMER_A_RUN),
        (Gear::Lash, Gear::Lash, LASH_A_RUN),
        (Gear::Fang, Gear::None, 0),
    ] {
        let (mut w, host, run) = alone();
        // He is drawn with the Old Mint's hammer every time.
        assert_eq!(w.monsters(run).leaves, Gear::Hammer);
        w.set_monsters(run, |monsters| {
            monsters.leaves = leaves;
            monsters.list[MASTER] = Monster {
                kind: Kind::Mintmaster,
                x: 7,
                y: 4,
                health: 1,
                ..Monster::default()
            };
            // Out of the way of the blow.
            monsters.list[NEAR].health = 0;
        });
        swing(&mut w, run, &host, Left).unwrap();
        let player = w.player(run, &host);
        assert_eq!(player.find, leaves);
        assert_eq!((player.worn[2], player.arm_left), (in_hand, left));
    }
}

#[test]
fn once_the_usurer_has_collected_a_crack_is_paid_at_once() {
    let (mut w, host, run, _) = armed(Gear::Lash);
    // He has been and taken what was owed: there is no debt left to add to.
    let taken = 3 * HELLER;
    w.set_monsters(run, |monsters| monsters.collected[0] = taken);
    let carried = w.run(run).carried(&w.player(run, &host), &w.monsters(run));
    loose(&mut w, run, &host, Right).unwrap();
    let player = w.player(run, &host);
    assert_eq!(player.charged, 0);
    assert_eq!(w.monsters(run).collected[0], taken + LASH_PRICE);
    assert_eq!(
        w.run(run).carried(&player, &w.monsters(run)),
        carried - LASH_PRICE
    );
}

#[test]
fn a_hero_with_nothing_left_cannot_crack_the_lash() {
    let (mut w, host, run, _) = armed(Gear::Lash);
    w.set_monsters(run, |monsters| monsters.collected[0] = HELLER);
    let carried = w.run(run).carried(&w.player(run, &host), &w.monsters(run));
    w.set_monsters(run, |monsters| monsters.collected[0] += carried);
    let left = w.player(run, &host).arm_left;
    // A crack is paid at once once he has collected: with nothing to pay, nothing is shaken loose.
    fails_with(loose(&mut w, run, &host, Right), "Broke");
    assert_eq!(w.player(run, &host).arm_left, left);
    assert_eq!(w.monsters(run).collected[0], HELLER + carried);
}

#[test]
fn a_hero_with_nothing_left_swings_the_blade_bare() {
    let (mut w, host, run, _) = armed(Gear::Blade);
    w.set_monsters(run, |monsters| monsters.collected[0] = HELLER);
    let carried = w.run(run).carried(&w.player(run, &host), &w.monsters(run));
    w.set_monsters(run, |monsters| monsters.collected[0] += carried);
    slime_at(&mut w, run, 1);
    swing(&mut w, run, &host, Left).unwrap();
    // The blow lands as the hero's own: no blade in it, and none of its blows used.
    assert_eq!(
        w.monsters(run).list[NEAR].health,
        SLIME_HEALTH + HEAVY_BLOW - 1
    );
    assert_eq!(w.player(run, &host).arm_left, BLADE_A_RUN);
    assert_eq!(w.monsters(run).collected[0], HELLER + carried);
}
