mod common;

use {
    common::*,
    pawnished::{
        BOLT_HIT, CROSSBOW_A_RUN, CROSSBOW_CHARGES, HEAVY_BLOW, PIKE_A_RUN, PIKE_CHARGES,
        PIKE_PUSH, SLIME_HEALTH, SLIME_SIGHT,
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
