mod common;

use {
    common::*,
    pawnished::{
        Monster, ATTACK_SLOTS, HEART, HEAVY_BLOW, LINE_REACH, MALLET_PUSH, PLAYER_HEALTH,
        PLAYER_HIT, SLIME_HEALTH, THROW_FAR, THROW_NEAR,
    },
    Direction::*,
    Hero::*,
};

/// How far the yard reaches to the right of the hero.
const YARD: u8 = THROW_FAR + 1;

/// A lone hero of the given kind with an empty yard before them: the tiles
/// to their right are floor, and so is the row above and the row below.
/// Only the slimes a test puts down are there. Returns where the hero stands.
fn yard(hero: Hero) -> (World, Keypair, Pubkey, (u8, u8)) {
    let (mut w, host, run) = alone();
    let map = first_map(w.run(run).room);
    let open = |(x, y): (u8, u8)| {
        (0..=YARD).all(|dx| (y - 1..=y + 1).all(|row| !map.is_wall(x + dx, row)))
    };
    let at = (1..u8::MAX)
        .flat_map(|y| (1..u8::MAX - YARD).map(move |x| (x, y)))
        .find(|&at| open(at))
        .unwrap();
    w.place(run, &host, at);
    w.set_player(run, &host, |player| player.hero = hero);
    put_to_sleep(&mut w, run);
    (w, host, run, at)
}

/// Takes every slime off the map, with a rest too long for any to wake.
fn put_to_sleep(w: &mut World, run: Pubkey) {
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            (monster.health, monster.wait) = (0, u8::MAX);
        }
    });
}

/// Puts a slime on each of these tiles, given as steps from `from`. They
/// rest long enough to stay where they are.
fn slimes(w: &mut World, run: Pubkey, from: (u8, u8), steps: &[(i8, i8)]) {
    w.set_monsters(run, |monsters| {
        for (i, (dx, dy)) in steps.iter().enumerate() {
            monsters.list[i] = Monster {
                x: from.0.wrapping_add_signed(*dx),
                y: from.1.wrapping_add_signed(*dy),
                health: SLIME_HEALTH,
                wait: u8::MAX,
                ..Default::default()
            };
        }
    });
}

fn healths(w: &World, run: Pubkey, count: usize) -> Vec<u8> {
    let monsters = w.monsters(run);
    monsters.list[..count].iter().map(|m| m.health).collect()
}

#[test]
fn garrick_has_a_heart_more_and_wren_a_heart_less() {
    let mut w = World::new();
    let pair: [Keypair; 2] = humans();
    let run = w.play(RoomSize::Duel, &pair);
    let health = w.monsters(run).health;
    assert_eq!(health[..2], [PLAYER_HEALTH + HEART, PLAYER_HEALTH - HEART]);
    // Nobody sits in the other seats.
    assert!(health[2..].iter().all(|h| *h == 0));
    assert_eq!(Oswin.health(), PLAYER_HEALTH);
}

#[test]
fn a_heavier_weapon_is_slower() {
    for hero in [Garrick, Wren, Oswin, Brannoc, Sylvae, Kestrel, Pell, Mags] {
        let (mut w, host, run, at) = yard(hero);
        let thrown = hero.reach() == pawnished::Reach::Thrown;
        let away = if thrown { THROW_NEAR as i8 } else { 1 };
        slimes(&mut w, run, at, &[(away, 0)]);
        let before = w.slot();
        swing(&mut w, run, &host, Right).unwrap();
        let took = w.player(run, &host).next_action_slot - before;
        assert_eq!(took, hero.swing_slots(), "{hero:?}");
    }
    assert!(Wren.swing_slots() < ATTACK_SLOTS);
    assert_eq!(Garrick.swing_slots(), ATTACK_SLOTS);
    assert!(Oswin.swing_slots() > Brannoc.swing_slots());
}

#[test]
fn a_sword_reaches_only_the_tile_in_front() {
    let (mut w, host, run, at) = yard(Garrick);
    slimes(&mut w, run, at, &[(1, 0), (2, 0), (1, 1)]);
    swing(&mut w, run, &host, Right).unwrap();
    // The one in front is hurt and thrown back if it can be: here another
    // slime stands behind it.
    let full = SLIME_HEALTH;
    assert_eq!(healths(&w, run, 3), [full - 1, full, full]);
    assert_eq!(slime(&w, run, 0), (at.0 + 1, at.1));
}

#[test]
fn a_glaive_goes_through_two_in_a_line() {
    for hero in [Sylvae, Pell] {
        let (mut w, host, run, at) = yard(hero);
        slimes(&mut w, run, at, &[(1, 0), (2, 0), (3, 0)]);
        swing(&mut w, run, &host, Right).unwrap();
        let full = SLIME_HEALTH;
        assert_eq!(healths(&w, run, 3), [full - 1, full - 1, full]);
    }

    // One alone is hit once, and thrown back onto the second tile.
    let (mut w, host, run, at) = yard(Sylvae);
    slimes(&mut w, run, at, &[(1, 0)]);
    swing(&mut w, run, &host, Right).unwrap();
    assert_eq!(healths(&w, run, 1), [SLIME_HEALTH - 1]);
    assert_eq!(slime(&w, run, 0), (at.0 + 2, at.1));

    // It also finds one that keeps its distance.
    let (mut w, host, run, at) = yard(Sylvae);
    slimes(&mut w, run, at, &[(2, 0)]);
    swing(&mut w, run, &host, Right).unwrap();
    assert_eq!(healths(&w, run, 1), [SLIME_HEALTH - 1]);
    assert_eq!(slime(&w, run, 0), (at.0 + 3, at.1));
}

#[test]
fn an_axe_sweeps_the_three_tiles_before_it() {
    let (mut w, host, run, at) = yard(Brannoc);
    slimes(&mut w, run, at, &[(1, -1), (1, 0), (1, 1), (2, 0), (0, 1)]);
    swing(&mut w, run, &host, Right).unwrap();
    let full = SLIME_HEALTH;
    assert_eq!(
        healths(&w, run, 5),
        [full - 1, full - 1, full - 1, full, full]
    );
    // The two at the sides had room behind them.
    assert_eq!(slime(&w, run, 0), (at.0 + 2, at.1 - 1));
    assert_eq!(slime(&w, run, 2), (at.0 + 2, at.1 + 1));

    // A swing with nobody in front still lands on the sides.
    let (mut w, host, run, at) = yard(Brannoc);
    slimes(&mut w, run, at, &[(1, 1)]);
    swing(&mut w, run, &host, Right).unwrap();
    assert_eq!(healths(&w, run, 1), [SLIME_HEALTH - 1]);
}

#[test]
fn a_vial_breaks_on_the_first_one_at_a_distance() {
    for far in THROW_NEAR..=THROW_FAR {
        let (mut w, host, run, at) = yard(Oswin);
        slimes(&mut w, run, at, &[(far as i8, 0), (far as i8 + 1, 0)]);
        swing(&mut w, run, &host, Right).unwrap();
        assert_eq!(healths(&w, run, 2), [SLIME_HEALTH - 1, SLIME_HEALTH]);
    }
}

#[test]
fn a_vial_is_no_use_up_close_or_too_far() {
    let (mut w, host, run, at) = yard(Oswin);
    slimes(&mut w, run, at, &[(THROW_FAR as i8 + 1, 0)]);
    fails_with(swing(&mut w, run, &host, Right), "Missed");

    // One at his feet is in the way of the one behind it.
    slimes(&mut w, run, at, &[(1, 0), (2, 0)]);
    fails_with(swing(&mut w, run, &host, Right), "Missed");
    assert_eq!(healths(&w, run, 2), [SLIME_HEALTH; 2]);
}

#[test]
fn nothing_reaches_through_a_wall() {
    // A floor tile with wall straight above it, and a slime behind that wall.
    let map = first_map(RoomSize::Squad);
    let (x, y) = (2..u8::MAX)
        .flat_map(|y| (1..u8::MAX).map(move |x| (x, y)))
        .find(|&(x, y)| !map.is_wall(x, y) && map.is_wall(x, y - 1))
        .unwrap();
    for hero in [Sylvae, Oswin, Brannoc] {
        let (mut w, host, run, _) = yard(hero);
        w.place(run, &host, (x, y));
        slimes(&mut w, run, (x, y), &[(0, -2)]);
        fails_with(swing(&mut w, run, &host, Up), "Missed");
    }
}

#[test]
fn twin_blades_cut_deep_into_a_monster_that_looks_away() {
    // It winds up at somebody else, or at where she stood a moment ago.
    for (aim, power) in [(Some(Up), HEAVY_BLOW), (Some(Left), 1), (None, 1)] {
        let (mut w, host, run, at) = yard(Kestrel);
        slimes(&mut w, run, at, &[(1, 0)]);
        w.set_monsters(run, |monsters| monsters.list[0].aim = aim);
        swing(&mut w, run, &host, Right).unwrap();
        assert_eq!(healths(&w, run, 1), [SLIME_HEALTH - power], "{aim:?}");
    }

    // Nobody else has the knack.
    let (mut w, host, run, at) = yard(Garrick);
    slimes(&mut w, run, at, &[(1, 0)]);
    w.set_monsters(run, |monsters| monsters.list[0].aim = Some(Up));
    swing(&mut w, run, &host, Right).unwrap();
    assert_eq!(healths(&w, run, 1), [SLIME_HEALTH - 1]);
}

#[test]
fn a_mallet_throws_a_monster_two_tiles() {
    let (mut w, host, run, at) = yard(Mags);
    slimes(&mut w, run, at, &[(1, 0)]);
    swing(&mut w, run, &host, Right).unwrap();
    assert_eq!(slime(&w, run, 0), (at.0 + 1 + MALLET_PUSH, at.1));

    // Only as far as there is room.
    let (mut w, host, run, at) = yard(Mags);
    slimes(&mut w, run, at, &[(1, 0), (3, 0)]);
    swing(&mut w, run, &host, Right).unwrap();
    assert_eq!(slime(&w, run, 0), (at.0 + 2, at.1));
    assert_eq!(healths(&w, run, 2), [SLIME_HEALTH - 1, SLIME_HEALTH]);
}

/// Two heroes in a duel far from any slime: the host of the given kind,
/// and the guest this many tiles to their right.
fn rivals(hero: Hero, apart: u8) -> (World, [Keypair; 2], Pubkey) {
    let mut w = World::new();
    let pair: [Keypair; 2] = humans();
    let run = w.play(RoomSize::Duel, &pair);
    let map = first_map(RoomSize::Duel);
    let at = (1..u8::MAX)
        .flat_map(|y| (1..u8::MAX - YARD).map(move |x| (x, y)))
        .find(|&(x, y)| (0..=YARD).all(|dx| !map.is_wall(x + dx, y)))
        .unwrap();
    put_to_sleep(&mut w, run);
    w.place(run, &pair[0], at);
    w.place(run, &pair[1], (at.0 + apart, at.1));
    w.set_player(run, &pair[0], |player| player.hero = hero);
    (w, pair, run)
}

#[test]
fn a_crook_lands_half_as_hard_on_a_hero() {
    let (mut w, [a, _], run) = rivals(Pell, LINE_REACH);
    swing(&mut w, run, &a, Right).unwrap();
    assert_eq!(w.monsters(run).damage[1], PLAYER_HIT / 2);

    let (mut w, [a, _], run) = rivals(Sylvae, LINE_REACH);
    swing(&mut w, run, &a, Right).unwrap();
    assert_eq!(w.monsters(run).damage[1], PLAYER_HIT);
}

#[test]
fn no_weapon_shoves_a_hero_or_cuts_one_deeper() {
    for hero in [Mags, Kestrel, Brannoc] {
        let (mut w, [a, b], run) = rivals(hero, 1);
        let stood = position(&w, run, &b);
        swing(&mut w, run, &a, Right).unwrap();
        assert_eq!(w.monsters(run).damage[1], PLAYER_HIT, "{hero:?}");
        assert_eq!(position(&w, run, &b), stood);
    }
}

#[test]
fn a_vial_reaches_a_hero_across_the_room() {
    let (mut w, [a, _], run) = rivals(Oswin, THROW_FAR);
    swing(&mut w, run, &a, Right).unwrap();
    assert_eq!(w.monsters(run).damage[1], PLAYER_HIT);

    let (mut w, [a, _], run) = rivals(Oswin, 1);
    fails_with(swing(&mut w, run, &a, Right), "Missed");
}
