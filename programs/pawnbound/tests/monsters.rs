mod common;

use {
    common::*,
    pawnbound::{
        ATTACK_SLOTS, CALM_TICKS, MAX_TICKS_PER_CALL, PLAYER_HEALTH, SLIME_DROP_PERCENT,
        SLIME_HEALTH, SLIME_HIT, SLIME_SIGHT, SLIME_WINDUP_TICKS, TICK_SLOTS,
    },
    std::collections::{HashMap, VecDeque},
    Direction::{Down, Left, Right, Up},
};

/// One hero alone on the duel map. They spawn on (11, 4); the nearest slime,
/// the first in the list, waits on (5, 5).
fn alone() -> (World, Keypair, Pubkey) {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    (w, host, run)
}

fn position(w: &World, run: Pubkey, who: &Keypair) -> (u8, u8) {
    let p = w.player(run, who);
    (p.x, p.y)
}

fn slime(w: &World, run: Pubkey, i: usize) -> (u8, u8) {
    let m = w.monsters(run).list[i];
    (m.x, m.y)
}

/// Waits until the hero may act again and returns the number to send.
fn ready(w: &mut World, run: Pubkey, who: &Keypair) -> u32 {
    let p = w.player(run, who);
    if w.slot() < p.next_action_slot {
        w.svm.warp_to_slot(p.next_action_slot);
    }
    p.last_action + 1
}

fn step(w: &mut World, run: Pubkey, who: &Keypair, direction: Direction) {
    let number = ready(w, run, who);
    w.step(run, who, direction, number).unwrap();
}

fn swing(w: &mut World, run: Pubkey, who: &Keypair, direction: Direction) -> Result<(), String> {
    let number = ready(w, run, who);
    w.attack(run, who, direction, number)
}

/// Walks the shortest way to a tile, around walls and monsters.
fn walk_to(w: &mut World, run: Pubkey, who: &Keypair, target: (u8, u8)) {
    let map = Map::of(w.read::<Run>(Ephemeral, &run).room);
    let monsters = w.monsters(run);
    let start = position(w, run, who);
    let mut came_by = HashMap::from([(start, None)]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, y)) = queue.pop_front() {
        for direction in [Up, Right, Down, Left] {
            let next = direction.from(x, y);
            let open = !map.is_wall(next.0, next.1) && monsters.at(next.0, next.1).is_none();
            if open && !came_by.contains_key(&next) {
                came_by.insert(next, Some(((x, y), direction)));
                queue.push_back(next);
            }
        }
    }
    let mut path = Vec::new();
    let mut at = target;
    while let Some((before, direction)) = came_by[&at] {
        path.push(direction);
        at = before;
    }
    for direction in path.into_iter().rev() {
        step(w, run, who, direction);
    }
    assert_eq!(position(w, run, who), target);
}

/// The hero stands on (8, 4) and the calm is over: the slime has hopped from
/// (5, 5) to (8, 5), right below them, and is about to wind up.
fn slime_at_their_feet() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, (8, 4));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS - w.monsters(run).ticks + 3);
    assert_eq!(slime(&w, run, 0), (8, 5));
    (w, host, run)
}

#[test]
fn slimes_wait_on_their_spawns() {
    let (w, _, run) = alone();
    let spawns = Map::of(RoomSize::Solo).slimes();
    let monsters = w.monsters(run);
    assert_eq!(spawns.len(), 8);
    for (i, monster) in monsters.list.iter().enumerate() {
        match spawns.get(i) {
            Some(spawn) => assert_eq!(
                (monster.x, monster.y, monster.health),
                (spawn.0, spawn.1, SLIME_HEALTH)
            ),
            None => assert_eq!(monster.health, 0),
        }
    }
}

#[test]
fn nothing_stirs_in_the_first_seconds() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, (8, 4));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS - w.monsters(run).ticks);
    assert_eq!(slime(&w, run, 0), (5, 5));

    // Then it comes hopping, one tile a tick.
    for x in 6..=8 {
        w.ticks(run, 1);
        assert_eq!(slime(&w, run, 0), (x, 5));
    }
}

#[test]
fn a_slime_only_notices_a_hero_who_comes_close() {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, (9, 4));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS + 2 - w.monsters(run).ticks);
    assert_eq!(SLIME_SIGHT, 4);
    assert_eq!(slime(&w, run, 0), (5, 5));

    step(&mut w, run, &host, Left);
    w.ticks(run, 1);
    assert_eq!(slime(&w, run, 0), (6, 5));
}

/// Two heroes on the duel map. The fifth slime waits on (21, 21); the guest
/// stands two tiles to its right, the host comes down to `host_at` above it.
/// Returns the damage each of them has taken once the slime has pounced.
fn two_near_a_slime(host_at: (u8, u8)) -> (u16, u16) {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    walk_to(&mut w, run, &guest, (23, 21));
    walk_to(&mut w, run, &host, host_at);
    // Until the first pounce lands.
    while w.monsters(run).damage == [0; 8] {
        w.ticks(run, 1);
    }
    let damage = w.monsters(run).damage;
    (damage[0], damage[1])
}

#[test]
fn a_slime_goes_for_the_nearest_hero() {
    let (host, guest) = two_near_a_slime((21, 17));
    assert!(host == 0 && guest > 0);
}

#[test]
fn the_lower_seat_is_picked_when_two_are_as_near() {
    let (host, guest) = two_near_a_slime((21, 19));
    assert!(host > 0 && guest == 0);
}

#[test]
fn a_slime_winds_up_and_pounces() {
    let (mut w, host, run) = slime_at_their_feet();

    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[0].aim, Some(Up));
    w.ticks(run, SLIME_WINDUP_TICKS as u32 - 1);
    assert_eq!(w.monsters(run).damage[0], 0);
    w.ticks(run, 1);
    let monsters = w.monsters(run);
    assert_eq!(monsters.damage[0], SLIME_HIT);
    assert_eq!(monsters.list[0].aim, None);
    assert_eq!(slime(&w, run, 0), (8, 5));

    // A hero who stands still is hit again and again, until they fall.
    w.ticks(run, 3);
    assert_eq!(w.monsters(run).damage[0], 2 * SLIME_HIT);
    w.ticks(run, 3 * 3);
    let monsters = w.monsters(run);
    assert_eq!(monsters.damage[0], PLAYER_HEALTH);
    assert!(monsters.is_dead(0));

    // The dead do nothing, and the slime loses interest.
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Left, number), "Dead");
    fails_with(w.attack(run, &host, Down, number), "Dead");
    for _ in 0..6 {
        w.ticks(run, 1);
        let monsters = w.monsters(run);
        assert_eq!(monsters.damage[0], PLAYER_HEALTH);
        assert_eq!(monsters.list[0].aim, None);
        assert_eq!(slime(&w, run, 0), (8, 5));
    }
}

#[test]
fn a_slime_hops_closer_before_it_winds_up() {
    let (mut w, host, run) = alone();
    // Three tiles above the slime, in a straight line: one too far to pounce.
    walk_to(&mut w, run, &host, (5, 2));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS + 1 - w.monsters(run).ticks);
    assert_eq!(slime(&w, run, 0), (5, 4));
    assert_eq!(w.monsters(run).list[0].aim, None);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[0].aim, Some(Up));
}

#[test]
fn a_fallen_hero_is_in_nobodys_way() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    walk_to(&mut w, run, &host, (8, 4));
    w.catch_up(run);
    while !w.monsters(run).is_dead(0) {
        w.ticks(run, 1);
    }
    assert_eq!(slime(&w, run, 0), (8, 5));

    // The guest comes to stand beyond the body. The slime hops straight over
    // it and has pounced twice by the end of one full catch-up.
    walk_to(&mut w, run, &guest, (8, 1));
    w.tick(run).unwrap();
    assert_eq!(slime(&w, run, 0), (8, 2));
    assert_eq!(w.monsters(run).damage[1], 2 * SLIME_HIT);
}

#[test]
fn stepping_aside_makes_the_pounce_miss() {
    let (mut w, host, run) = slime_at_their_feet();
    w.ticks(run, 1);
    step(&mut w, run, &host, Left);

    // The slime leaps its two tiles past where the hero stood.
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    assert_eq!(slime(&w, run, 0), (8, 3));
    assert_eq!(w.monsters(run).damage[0], 0);
}

#[test]
fn a_slime_only_pounces_as_far_as_it_can_reach() {
    let (mut w, host, run) = slime_at_their_feet();
    w.ticks(run, 1);
    // Two tiles away is still in its way, three is not.
    walk_to(&mut w, run, &host, (8, 3));
    w.ticks(run, SLIME_WINDUP_TICKS as u32);
    assert_eq!(w.monsters(run).damage[0], SLIME_HIT);
    assert_eq!(slime(&w, run, 0), (8, 4));
}

#[test]
fn a_wall_between_them_keeps_a_hero_safe() {
    let (mut w, host, run) = alone();
    // The third slime waits on (19, 13), with a wall on (19, 12).
    walk_to(&mut w, run, &host, (19, 11));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS.saturating_sub(w.monsters(run).ticks));

    // It can't pounce through the wall, so it tries to get round it.
    let mut seen = Vec::new();
    for _ in 0..8 {
        w.ticks(run, 1);
        seen.push(slime(&w, run, 2));
        assert_eq!(w.monsters(run).list[2].aim, None);
    }
    assert!(seen.contains(&(20, 13)));
    assert_eq!(w.monsters(run).damage[0], 0);
}

#[test]
fn a_slime_is_in_the_way() {
    let (mut w, host, run) = slime_at_their_feet();
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Down, number), "Blocked");
}

#[test]
fn a_hit_throws_a_slime_back_and_breaks_its_wind_up() {
    let (mut w, host, run) = slime_at_their_feet();
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[0].aim, Some(Up));

    swing(&mut w, run, &host, Down).unwrap();
    let hit = w.monsters(run).list[0];
    assert_eq!((hit.x, hit.y), (8, 6));
    assert_eq!(hit.health, SLIME_HEALTH - 1);
    assert_eq!((hit.aim, hit.wait), (None, SLIME_WINDUP_TICKS));
    assert_eq!(w.player(run, &host).heller, 0);

    // A swing takes its time.
    let number = w.player(run, &host).last_action + 1;
    assert_eq!(
        w.player(run, &host).next_action_slot,
        w.slot() + ATTACK_SLOTS
    );
    fails_with(w.attack(run, &host, Down, number), "TooSoon");
    fails_with(w.attack(run, &host, Down, number - 1), "OldAction");

    // The slime needs a moment before it winds up again.
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[0].aim, None);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).list[0].aim, Some(Up));

    fails_with(swing(&mut w, run, &host, Left), "Missed");
}

#[test]
fn a_swing_lets_the_monsters_catch_up_first() {
    let (mut w, host, run) = slime_at_their_feet();
    let before = w.monsters(run).ticks;
    // Nobody ticks for three ticks: time for the slime to wind up and pounce.
    w.wait_slots(3 * TICK_SLOTS);
    swing(&mut w, run, &host, Down).unwrap();

    let monsters = w.monsters(run);
    assert_eq!(monsters.ticks, before + 3);
    assert_eq!(monsters.damage[0], SLIME_HIT);
    assert_eq!(monsters.list[0].health, SLIME_HEALTH - 1);
    // The hit holds it off for as long as a wind-up takes.
    assert_eq!(monsters.list[0].wait, SLIME_WINDUP_TICKS);
}

#[test]
fn nobody_swings_once_time_is_up() {
    let (mut w, host, run) = slime_at_their_feet();
    let end = w.read::<Run>(Ephemeral, &run).ends_at_slot;
    w.svm.warp_to_slot(end);
    fails_with(w.attack(run, &host, Down, 100), "NotRunning");
}

/// A wallet with a seat in two runs can't bring its hero from one into the
/// other, and nobody places their monsters in someone else's run.
#[test]
fn two_runs_never_mix() {
    let mut w = World::new();
    let (host, other) = (Keypair::new(), Keypair::new());
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    let another = w.create(&other, RoomSize::Duel, PURSE).unwrap();
    w.join(another, &host).unwrap();
    w.start(another, &other).unwrap();
    let players = [&other, &host].map(|p| player_address(&another, &p.pubkey()));
    for player in players {
        w.delegate(another, player).unwrap();
    }

    let mut begin = instruction(
        pawnbound::accounts::BeginRun {
            run: another,
            monsters: monsters_address(&run),
        },
        pawnbound::instruction::BeginRun {},
    );
    begin
        .accounts
        .extend(players.iter().map(|p| AccountMeta::new(*p, false)));
    fails_with(
        w.send_to(Ephemeral, begin, &[&Keypair::new()]),
        "ConstraintHasOne",
    );
    w.begin(another, &players).unwrap();

    let mut visit = instruction(
        pawnbound::accounts::Attack {
            wallet: host.pubkey(),
            run: another,
            monsters: monsters_address(&another),
            player: player_address(&run, &host.pubkey()),
        },
        pawnbound::instruction::Attack {
            direction: Left,
            number: 1,
        },
    );
    visit.accounts.extend(w.players_of(another));
    fails_with(w.send_to(Ephemeral, visit, &[&host]), "ConstraintHasOne");
}

#[test]
fn nobody_swings_for_another_player() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    let mut theft = instruction(
        pawnbound::accounts::Attack {
            wallet: guest.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        pawnbound::instruction::Attack {
            direction: Left,
            number: 1,
        },
    );
    theft.accounts.extend(w.players_of(run));
    fails_with(w.send_to(Ephemeral, theft, &[&guest]), "ConstraintHasOne");
}

#[test]
fn a_slime_against_a_wall_takes_the_hit_where_it_stands() {
    let (mut w, host, run) = alone();
    // The fourth slime waits on (30, 13), with the wall right behind it.
    walk_to(&mut w, run, &host, (29, 13));
    swing(&mut w, run, &host, Right).unwrap();
    let hit = w.monsters(run).list[3];
    assert_eq!((hit.x, hit.y, hit.health), (30, 13, SLIME_HEALTH - 1));
}

#[test]
fn killing_a_slime_pays_a_share_of_the_purse() {
    let (mut w, host, run) = slime_at_their_feet();
    for _ in 0..60 {
        let target = w.monsters(run).list[0];
        if target.health == 0 {
            break;
        }
        let (x, y) = position(&w, run, &host);
        let toward = match (target.x.cmp(&x), target.y.cmp(&y)) {
            (std::cmp::Ordering::Less, _) => Left,
            (std::cmp::Ordering::Greater, _) => Right,
            (_, std::cmp::Ordering::Less) => Up,
            _ => Down,
        };
        if toward.from(x, y) == (target.x, target.y) {
            swing(&mut w, run, &host, toward).unwrap();
        } else {
            let number = ready(&mut w, run, &host);
            // A step can fail when the slime has just hopped into the way.
            let _ = w.step(run, &host, toward, number);
        }
    }
    assert_eq!(w.monsters(run).list[0].health, 0);
    assert_eq!(
        w.player(run, &host).heller,
        PURSE * SLIME_DROP_PERCENT / 100
    );
    assert!(!w.monsters(run).is_dead(0));

    // A dead slime is in nobody's way.
    let dead = slime(&w, run, 0);
    walk_to(&mut w, run, &host, dead);
}

#[test]
fn a_late_tick_catches_up_a_few_ticks_at_a_time() {
    let (mut w, _, run) = alone();
    w.wait_slots(20 * TICK_SLOTS + 3);
    w.tick(run).unwrap();
    assert_eq!(w.monsters(run).ticks, MAX_TICKS_PER_CALL);
    w.tick(run).unwrap();
    assert_eq!(w.monsters(run).ticks, 2 * MAX_TICKS_PER_CALL);
    w.tick(run).unwrap();
    w.tick(run).unwrap();
    assert_eq!(w.monsters(run).ticks, 20);
}

#[test]
fn the_monsters_stop_when_time_is_up() {
    let (mut w, _, run) = alone();
    let state: Run = w.read(Ephemeral, &run);
    w.wait_slots(state.room.run_slots() + 10 * TICK_SLOTS);
    let total = (state.room.run_slots() / TICK_SLOTS) as u32;
    for _ in 0..total / MAX_TICKS_PER_CALL + 2 {
        w.tick(run).unwrap();
    }
    assert_eq!(w.monsters(run).ticks, total);
}

#[test]
fn a_tick_needs_every_player() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    w.start(run, &host).unwrap();
    let players = [&host, &guest].map(|p| player_address(&run, &p.pubkey()));
    for player in players {
        w.delegate(run, player).unwrap();
    }
    fails_with(w.tick(run), "NotRunning");
    w.begin(run, &players).unwrap();

    let monsters = monsters_address(&run);
    let tick = |players: &[Pubkey]| {
        let mut tick = instruction(
            pawnbound::accounts::TickRun { run, monsters },
            pawnbound::instruction::TickRun {},
        );
        tick.accounts
            .extend(players.iter().map(|p| AccountMeta::new_readonly(*p, false)));
        tick
    };
    for wrong in [
        &players[..1],
        &[players[1], players[0]],
        &[players[0], players[0]],
    ] {
        fails_with(
            w.send_to(Ephemeral, tick(wrong), &[&Keypair::new()]),
            "WrongPlayers",
        );
    }
    w.send_to(Ephemeral, tick(&players), &[&Keypair::new()])
        .unwrap();
}

#[test]
fn the_monsters_of_another_run_do_not_count() {
    let (mut w, host, run) = alone();
    let other = Keypair::new();
    let another = w.play(RoomSize::Solo, &[other.insecure_clone()]);
    let monsters = monsters_address(&another);
    let player = player_address(&run, &host.pubkey());
    let wallet = host.pubkey();

    let step = instruction(
        pawnbound::accounts::MovePlayer {
            wallet,
            run,
            monsters,
            player,
        },
        pawnbound::instruction::MovePlayer {
            direction: Left,
            number: 1,
        },
    );
    let mut attack = instruction(
        pawnbound::accounts::Attack {
            wallet,
            run,
            monsters,
            player,
        },
        pawnbound::instruction::Attack {
            direction: Left,
            number: 1,
        },
    );
    let mut tick = instruction(
        pawnbound::accounts::TickRun { run, monsters },
        pawnbound::instruction::TickRun {},
    );
    attack.accounts.extend(w.players_of(run));
    tick.accounts.extend(w.players_of(run));
    for swapped in [step, attack, tick] {
        fails_with(w.send_to(Ephemeral, swapped, &[&host]), "ConstraintHasOne");
    }
}

/// Without a compute budget instruction a transaction gets 200,000 units.
/// The largest catch-up in the fullest room has to fit with room to spare.
#[test]
fn a_tick_in_a_full_room_fits_the_budget() {
    let mut w = World::new();
    let everyone: Vec<_> = (0..8).map(|_| Keypair::new()).collect();
    let run = w.play(RoomSize::Full, &everyone);
    w.wait_slots(3 * MAX_TICKS_PER_CALL as u64 * TICK_SLOTS);
    for _ in 0..3 {
        w.tick(run).unwrap();
    }
    assert_eq!(w.monsters(run).ticks, 3 * MAX_TICKS_PER_CALL);
    assert!(w.last_cost < 120_000, "{} units", w.last_cost);
}

/// In the full map two slimes wait close together, on (9, 25) and (8, 29).
/// A hero between them draws both and steps out of their pounces, so the
/// slimes leap at each other. The checks in `ticks` do the rest.
#[test]
fn slimes_never_land_on_each_other() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Full, &[host.insecure_clone()]);
    let map = Map::of(RoomSize::Full);
    walk_to(&mut w, run, &host, (13, 24));
    w.catch_up(run);
    for direction in [Left, Left, Left, Left, Left, Down, Down, Down] {
        step(&mut w, run, &host, direction);
        w.catch_up(run);
    }

    let mut stopped_by_a_slime = 0;
    for _ in 0..80 {
        let before = w.monsters(run);
        let (x, y) = position(&w, run, &host);
        // A pounce that lands on the next tick and has the hero in its way.
        let coming = before.list.iter().any(|m| {
            let Some(aim) = m.aim.filter(|_| m.health > 0 && m.wait == 1) else {
                return false;
            };
            let first = aim.from(m.x, m.y);
            first == (x, y)
                || (!map.is_wall(first.0, first.1) && aim.from(first.0, first.1) == (x, y))
        });
        if coming {
            let number = ready(&mut w, run, &host);
            let aside = [Left, Right, Up, Down]
                .into_iter()
                .find(|d| w.step(run, &host, *d, number).is_ok());
            assert!(aside.is_some());
        }
        w.ticks(run, 1);

        let after = w.monsters(run);
        for (was, now) in before.list.iter().zip(&after.list) {
            let Some(aim) = was.aim.filter(|_| now.aim.is_none() && was.health > 0) else {
                continue;
            };
            let next = aim.from(now.x, now.y);
            let leapt = was.x.abs_diff(now.x) + was.y.abs_diff(now.y);
            if leapt < 2 && after.at(next.0, next.1).is_some() {
                stopped_by_a_slime += 1;
            }
        }
    }
    assert!(stopped_by_a_slime > 0);
}
