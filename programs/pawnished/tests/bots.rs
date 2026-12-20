mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, IMPS},
        BOT_HEALTH, BOT_HIT, CALM_TICKS, RESPAWN_TICKS, ROAM_LEASH,
    },
};

/// A duel that began with the host alone, and nothing else alive in it but
/// the bot in the second seat. The host stands on a tile beside it, and
/// `toward` is the way from there to the bot.
fn against_a_bot() -> (World, Keypair, Pubkey, Direction) {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Duel, &[host.insecure_clone()]);
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list[..IMPS] {
            monster.health = 0;
        }
    });
    let state = w.run(run);
    let map = Map::of(&state);
    let bot = w.monsters(run).list[IMPS + 1];
    let toward = [
        Direction::Up,
        Direction::Right,
        Direction::Down,
        Direction::Left,
    ]
    .into_iter()
    .find(|way| {
        let (x, y) = way.opposite().from(bot.x, bot.y);
        !map.is_wall(x, y)
    })
    .unwrap();
    w.place(run, &host, toward.opposite().from(bot.x, bot.y));
    (w, host, run, toward)
}

#[test]
fn a_bot_takes_every_seat_nobody_sat_in() {
    let mut w = World::new();
    let [a, b, c, d]: [Keypair; 4] = humans();
    let alone = w.play_as_drawn(RoomSize::Duel, &[a]);
    let pair = w.play_as_drawn(RoomSize::Squad, &[b, c]);
    let solo = w.play_as_drawn(RoomSize::Solo, &[d]);

    let bots = |w: &World, run: Pubkey| {
        let map = Map::of(&w.run(run));
        let list = w.monsters(run).list;
        let sits = |seat: usize| {
            let bot = list[IMPS + seat];
            let there = (bot.x, bot.y) == map.spawn(seat) && bot.health == BOT_HEALTH;
            bot.kind == Kind::Bot && there
        };
        (0..8).filter(|&seat| sits(seat)).collect::<Vec<_>>()
    };
    assert_eq!(bots(&w, alone), [1]);
    assert_eq!(bots(&w, pair), [2, 3]);
    assert_eq!(bots(&w, solo), [0usize; 0]);
}

#[test]
fn a_bot_strikes_the_hero_in_front_of_it_and_stays_where_it_stands() {
    let (mut w, _, run, _) = against_a_bot();
    let stood = w.monsters(run).list[IMPS + 1];
    // It draws back on the first tick after the calm and strikes on the next.
    w.ticks(run, CALM_TICKS + 2);
    let bot = w.monsters(run).list[IMPS + 1];
    assert_eq!(w.monsters(run).damage[0], BOT_HIT);
    assert_eq!((bot.x, bot.y), (stood.x, stood.y));
}

#[test]
fn a_bot_struck_down_pays_like_any_monster_and_stays_down() {
    let (mut w, host, run, toward) = against_a_bot();
    w.set_monsters(run, |monsters| monsters.list[IMPS + 1].health = 1);
    let left = w.monsters(run).loot_left;
    swing(&mut w, run, &host, toward).unwrap();

    let dust = w.player(run, &host).pouch();
    assert!(dust > 0);
    assert_eq!(w.monsters(run).loot_left, left - dust);
    assert_eq!(w.monsters(run).list[IMPS + 1].health, 0);

    // A slime would be back by now, and back again.
    w.ticks(run, 3 * RESPAWN_TICKS as u32);
    assert_eq!(w.monsters(run).list[IMPS + 1].health, 0);
}

/// A squad room with its host on open floor and no monster alive. Returns
/// the host's tile: the four to its right are open, and so are the rows
/// above and below them.
fn on_open_floor() -> (World, Keypair, Pubkey, (u8, u8)) {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Squad, &[host.insecure_clone()]);
    let map = Map::of(&w.run(run));
    let open = |x: u8, y: u8| (x..x + 5).all(|x| (y - 1..=y + 1).all(|y| !map.is_wall(x, y)));
    let at = (1..100u8)
        .flat_map(|y| (1..100u8).map(move |x| (x, y)))
        .find(|&(x, y)| open(x, y))
        .unwrap();
    w.place(run, &host, at);
    w.set_monsters(run, |monsters| {
        for monster in &mut monsters.list {
            monster.health = 0;
        }
    });
    (w, host, run, at)
}

fn bot_at(x: u8, y: u8, health: u8) -> Monster {
    Monster {
        kind: Kind::Bot,
        x,
        y,
        health,
        home: Some([x, y]),
        ..Default::default()
    }
}

#[test]
fn only_the_nearest_bot_goes_for_a_hero() {
    let (mut w, _, run, (x, y)) = on_open_floor();
    // One bot two tiles off and another four.
    w.set_monsters(run, |monsters| {
        monsters.list[IMPS + 1] = bot_at(x + 2, y, BOT_HEALTH);
        monsters.list[IMPS + 2] = bot_at(x + 4, y, BOT_HEALTH);
    });

    let mut aimed = false;
    for _ in 0..CALM_TICKS + 12 {
        w.ticks(run, 1);
        let [near, far] = [1, 2].map(|seat| w.monsters(run).list[IMPS + seat]);
        aimed |= near.aim.is_some();
        assert_eq!(far.aim, None);
        assert!(far.x.abs_diff(x) + far.y.abs_diff(y) > 1);
    }
    assert!(aimed);
    assert!(w.monsters(run).damage[0] >= BOT_HIT);
}

#[test]
fn a_bot_steps_back_after_its_blow_and_comes_in_again() {
    let (mut w, _, run, (x, y)) = on_open_floor();
    w.set_monsters(run, |monsters| {
        monsters.list[IMPS + 1] = bot_at(x + 1, y, BOT_HEALTH)
    });
    while w.monsters(run).damage[0] == 0 {
        w.ticks(run, 1);
    }
    let gap = |w: &World| {
        let bot = w.monsters(run).list[IMPS + 1];
        bot.x.abs_diff(x) + bot.y.abs_diff(y)
    };
    // It stands for a tick, and is out of reach on the next.
    w.ticks(run, 1);
    assert_eq!(gap(&w), 1);
    w.ticks(run, 1);
    assert_eq!(gap(&w), 2);
    // Five ticks after the first blow the second has landed.
    w.ticks(run, 3);
    assert_eq!(w.monsters(run).damage[0], 2 * BOT_HIT);
}

#[test]
fn a_bot_s_blow_leaves_a_hero_reeling() {
    let (mut w, host, run, (x, y)) = on_open_floor();
    w.set_monsters(run, |monsters| {
        monsters.list[IMPS + 1] = bot_at(x + 1, y, BOT_HEALTH)
    });
    while w.monsters(run).damage[0] == 0 {
        w.ticks(run, 1);
    }
    assert!(w.monsters(run).is_reeling(0));
    fails_with(swing(&mut w, run, &host, Direction::Right), "Reeling");
}

#[test]
fn a_blow_does_not_stop_a_bot() {
    let (mut w, host, run, (x, y)) = on_open_floor();
    w.set_monsters(run, |monsters| {
        monsters.list[IMPS + 1] = bot_at(x + 1, y, BOT_HEALTH)
    });
    while w.monsters(run).list[IMPS + 1].aim.is_none() {
        w.ticks(run, 1);
    }
    swing(&mut w, run, &host, Direction::Right).unwrap();
    let bot = w.monsters(run).list[IMPS + 1];
    assert!(bot.health < BOT_HEALTH);
    assert!(bot.aim.is_some() || w.monsters(run).damage[0] == BOT_HIT);
    w.ticks(run, 1);
    assert_eq!(w.monsters(run).damage[0], BOT_HIT);
}

#[test]
fn a_bot_with_nobody_in_sight_walks_further_than_a_slime_strays() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Duel, &[host.insecure_clone()]);
    w.spirit_away(run, &host);
    let [hx, hy] = w.monsters(run).list[IMPS + 1].home.unwrap();
    let mut furthest = 0;
    for _ in 0..120 {
        w.ticks(run, 1);
        let bot = w.monsters(run).list[IMPS + 1];
        furthest = furthest.max(bot.x.abs_diff(hx) + bot.y.abs_diff(hy));
    }
    assert!(furthest > ROAM_LEASH);
}
