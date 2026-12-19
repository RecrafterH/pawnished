mod common;

use {
    common::*,
    pawnished::{
        monsters::Kind, CALM_TICKS, HOARDER_TICKS, MAX_MONSTERS, MAX_TICKS_PER_CALL, ROAM_LEASH,
        ROAM_TICKS, SLIME_HIT, SLIME_WINDUP_TICKS, SOLO_WINDUP_TICKS, TICK_SLOTS,
    },
};

/// A room just as the oracle began it, with its only hero gone through the
/// gate: nothing is left for the slimes to go after.
fn empty_room(room: RoomSize) -> (World, Pubkey) {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play_as_drawn(room, &[host.insecure_clone()]);
    w.spirit_away(run, &host);
    (w, run)
}

/// How far each living slime is from where it rose. The Mintmaster, who may
/// have woken meanwhile, is not counted, and neither are the bots of the
/// empty seats.
fn strayed(w: &World, run: Pubkey) -> Vec<u8> {
    let alive = w.monsters(run).list.into_iter().filter(|m| m.health > 0);
    alive
        .filter(|m| m.kind != Kind::Mintmaster && m.kind != Kind::Bot)
        .filter_map(|m| m.home.map(|[x, y]| m.x.abs_diff(x) + m.y.abs_diff(y)))
        .collect()
}

#[test]
fn slimes_wander_but_stay_near_where_they_rose() {
    for room in [RoomSize::Solo, RoomSize::Squad, RoomSize::Full] {
        let (mut w, run) = empty_room(room);
        let mut furthest = 0;
        for _ in 0..30 * ROAM_TICKS {
            w.ticks(run, 1);
            let strayed = strayed(&w, run);
            assert_eq!(strayed.len(), first_map(room).slimes());
            furthest = furthest.max(strayed.into_iter().max().unwrap());
        }
        assert_eq!(furthest, ROAM_LEASH);
    }
}

#[test]
fn nothing_wanders_in_the_first_seconds() {
    let (mut w, run) = empty_room(RoomSize::Squad);
    w.ticks(run, CALM_TICKS);
    assert!(strayed(&w, run).into_iter().all(|steps| steps == 0));
}

/// Each slime has one tick in eight for its step, and no two neighbours in
/// the list share theirs.
#[test]
fn a_slime_takes_a_step_every_two_seconds_at_most() {
    let (mut w, run) = empty_room(RoomSize::Squad);
    w.ticks(run, CALM_TICKS);
    let mut steps = 0;
    for _ in 0..20 * ROAM_TICKS {
        let before = w.monsters(run);
        w.ticks(run, 1);
        let after = w.monsters(run);
        for (i, (was, is)) in before.list.iter().zip(after.list).enumerate() {
            // A bot in an empty seat keeps its own pace.
            if was.kind != Kind::Bot && (was.x, was.y) != (is.x, is.y) {
                assert!((before.ticks + i as u32).is_multiple_of(ROAM_TICKS));
                assert_eq!(was.x.abs_diff(is.x) + was.y.abs_diff(is.y), 1);
                steps += 1;
            }
        }
    }
    // The dice send some of them into a wall or past the leash.
    let turns = 20 * first_map(RoomSize::Squad).slimes();
    assert!(steps > turns / 4 && steps < turns, "{steps} of {turns}");
}

#[test]
fn a_slime_a_chase_has_led_away_goes_straight_back() {
    let (mut w, run) = empty_room(RoomSize::Squad);
    // The slime of (27, 13) has open floor to its left.
    let map = first_map(RoomSize::Squad);
    assert!((21..=27).all(|x| !map.is_wall(x, 13)));
    w.set_monsters(run, |monsters| {
        // Alone in the room, so nothing wanders into its way.
        for other in &mut monsters.list[1..] {
            (other.health, other.wait) = (0, u8::MAX);
        }
        (monsters.list[0].x, monsters.list[0].y) = (21, 13);
        monsters.list[0].home = Some([27, 13]);
    });
    w.ticks(run, CALM_TICKS);

    // Six tiles out: a step at each of its turns until it is near enough.
    for gap in (ROAM_LEASH..6).rev() {
        w.ticks(run, ROAM_TICKS);
        assert_eq!(strayed(&w, run)[0], gap);
    }
    for _ in 0..10 * ROAM_TICKS {
        w.ticks(run, 1);
        assert!(strayed(&w, run)[0] <= ROAM_LEASH);
    }
}

#[test]
fn the_hoarder_stays_where_it_woke() {
    let (mut w, run) = empty_room(RoomSize::Squad);
    w.ticks(run, HOARDER_TICKS + 1);
    let woke = w.monsters(run).list[MAX_MONSTERS - 1];
    assert_eq!((woke.kind, woke.home), (Kind::Hoarder, None));
    assert!(woke.health > 0);

    w.ticks(run, 10 * ROAM_TICKS);
    let hoarder = w.monsters(run).list[MAX_MONSTERS - 1];
    assert_eq!((hoarder.x, hoarder.y), (woke.x, woke.y));
}

/// A slime in front of a hero who stands still: the ticks from the moment
/// it takes aim until its pounce lands.
fn warning(room: RoomSize) -> u8 {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(room, &[host.insecure_clone()]);
    let (x, y) = position(&w, run, &host);
    let map = first_map(room);
    let beside = [
        Direction::Down,
        Direction::Right,
        Direction::Up,
        Direction::Left,
    ]
    .map(|direction| direction.from(x, y))
    .into_iter()
    .find(|&(x, y)| !map.is_wall(x, y))
    .unwrap();
    w.set_monsters(run, |monsters| {
        (monsters.list[0].x, monsters.list[0].y) = beside;
    });
    w.ticks(run, CALM_TICKS);

    let mut ticks = 0;
    while w.monsters(run).damage[0] == 0 {
        w.ticks(run, 1);
        ticks += w.monsters(run).list[0].aim.is_some() as u8;
    }
    assert_eq!(w.monsters(run).damage[0], SLIME_HIT);
    // The tick it took aim in, and all but the last of its wind-up.
    ticks
}

#[test]
fn a_hero_who_is_alone_gets_a_longer_warning() {
    assert_eq!(warning(RoomSize::Duel), SLIME_WINDUP_TICKS);
    assert_eq!(warning(RoomSize::Solo), SOLO_WINDUP_TICKS);
}

/// The largest catch-up in the fullest room, with every slime on the move
/// and every hero still to be looked for.
#[test]
fn a_tick_of_wandering_slimes_fits_the_budget() {
    let mut w = World::new();
    let everyone: Vec<_> = (0..8).map(|_| Keypair::new()).collect();
    let run = w.play_as_drawn(RoomSize::Full, &everyone);
    w.ticks(run, CALM_TICKS);
    for _ in 0..3 {
        w.wait_slots(MAX_TICKS_PER_CALL as u64 * TICK_SLOTS);
        w.tick(run).unwrap();
        assert!(w.last_cost < 120_000, "{} units", w.last_cost);
    }
    assert!(strayed(&w, run).into_iter().any(|steps| steps > 0));
}
