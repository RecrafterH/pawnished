mod common;

use {
    common::*,
    pawnished::{
        monsters::{Kind, Monster, IMPS},
        BOT_HEALTH, BOUNTY_CAP_PERCENT, BOUNTY_PERCENT, KEPT_ON_DEATH_PERCENT, KILLER_PERCENT,
        SLIME_SIGHT,
    },
};

const BOUNTY: u64 = PURSE * BOUNTY_PERCENT / 100;
const KEPT: u64 = PURSE * KEPT_ON_DEATH_PERCENT / 100;
const SPOILS: u64 = (PURSE - KEPT) * KILLER_PERCENT / 100;

/// Three heroes in a squad room, side by side where no slime can see
/// them: each can strike the one to their left.
fn in_a_row() -> (World, [Keypair; 3], Pubkey) {
    let mut w = World::new();
    let three: [Keypair; 3] = humans();
    let run = w.play(RoomSize::Squad, &three);
    let map = first_map(RoomSize::Squad);
    let monsters = w.monsters(run);
    let quiet = |(x, y): (u8, u8)| {
        let mut slimes = monsters.list.iter().filter(|m| m.health > 0);
        !map.is_wall(x, y) && slimes.all(|m| m.x.abs_diff(x) + m.y.abs_diff(y) > SLIME_SIGHT + 1)
    };
    let left = (1..u8::MAX)
        .flat_map(|y| (1..u8::MAX - 2).map(move |x| (x, y)))
        .find(|&(x, y)| (0..3).all(|step| quiet((x + step, y))))
        .unwrap();
    for (step, hero) in three.iter().enumerate() {
        w.place(run, hero, (left.0 + step as u8, left.1));
    }
    (w, three, run)
}

/// One hero strikes the one to their left until they fall.
fn strike_down(w: &mut World, run: Pubkey, by: &Keypair, fallen: &Keypair) {
    let seat = w.player(run, fallen).seat;
    while !w.monsters(run).is_dead(seat) {
        swing(w, run, by, Direction::Left).unwrap();
    }
}

#[test]
fn a_bounty_comes_out_of_what_a_hero_carries() {
    let (mut w, [a, b, _], run) = in_a_row();
    w.place_bounty(run, &a, &b).unwrap();
    w.place_bounty(run, &a, &b).unwrap();

    let (monsters, player) = (w.monsters(run), w.player(run, &a));
    assert_eq!(monsters.bounties, [0, 2 * BOUNTY, 0, 0, 0, 0, 0, 0]);
    assert_eq!(player.pledged, 2 * BOUNTY);
    assert_eq!(w.run(run).carried(&player, &monsters), PURSE - 2 * BOUNTY);
}

#[test]
fn whoever_strikes_the_hero_down_collects_the_bounty() {
    let (mut w, [a, b, c], run) = in_a_row();
    w.place_bounty(run, &a, &b).unwrap();
    strike_down(&mut w, run, &c, &b);
    assert_eq!(w.player(run, &c).heller, SPOILS + BOUNTY);
    assert_eq!(w.monsters(run).bounties[1], 0);

    // It is paid once: the run settles to the last coin.
    w.run_out(run);
    w.bring_home(run, &[a.pubkey(), b.pubkey(), c.pubkey()]);
    assert_eq!(w.heller(&escrow_address(&run)), 0);
}

#[test]
fn a_bounty_nobody_collects_is_gone_all_the_same() {
    let (mut w, [a, b, c], run) = in_a_row();
    w.place_bounty(run, &a, &b).unwrap();
    let state: Run = w.read(Ephemeral, &run);
    w.svm.warp_to_slot(state.ends_at_slot - 1);
    w.spirit_away(run, &a);
    let toll = w.toll_due(run, &a);
    w.run_out(run);
    w.bring_home(run, &[a.pubkey(), b.pubkey(), c.pubkey()]);
    assert_eq!(w.pocket(&a.pubkey()), POCKET - toll - BOUNTY);
    assert_eq!(w.heller(&escrow_address(&run)), 0);
}

#[test]
fn a_head_carries_no_more_than_half_a_purse() {
    let (mut w, [a, b, c], run) = in_a_row();
    let most = PURSE * BOUNTY_CAP_PERCENT / 100 / BOUNTY;
    for _ in 0..most {
        w.place_bounty(run, &a, &b).unwrap();
    }
    fails_with(w.place_bounty(run, &c, &b), "BountyFull");
    // Another head still takes one.
    w.place_bounty(run, &c, &a).unwrap();
}

#[test]
fn a_bounty_needs_a_head_and_free_heller() {
    let (mut w, [a, b, c], run) = in_a_row();
    fails_with(w.place_bounty(run, &a, &a), "NoSuchHead");
    w.spirit_away(run, &c);
    fails_with(w.place_bounty(run, &a, &c), "NoSuchHead");
    fails_with(w.place_bounty(run, &c, &a), "Gone");

    w.set_player(run, &a, |player| player.borrowed = 1);
    fails_with(w.place_bounty(run, &a, &b), "BountyInDebt");
    w.set_player(run, &b, |player| player.spent = PURSE);
    fails_with(w.place_bounty(run, &b, &a), "TooDear");
}

#[test]
fn a_duel_has_no_bounties() {
    let mut w = World::new();
    let [a, b]: [Keypair; 2] = humans();
    let run = w.play(RoomSize::Duel, &[a.insecure_clone(), b.insecure_clone()]);
    fails_with(w.place_bounty(run, &a, &b), "NoBounties");
}

#[test]
fn the_fallen_put_one_on_whoever_struck_them_down_out_of_what_they_kept() {
    let (mut w, [a, b, c], run) = in_a_row();
    strike_down(&mut w, run, &b, &a);
    fails_with(w.place_bounty(run, &a, &c), "NoRevenge");
    w.place_bounty(run, &a, &b).unwrap();
    fails_with(w.place_bounty(run, &a, &b), "NoRevenge");
    assert_eq!(w.player(run, &a).revenge, BOUNTY);

    // The third hero collects it along with what the killer had taken.
    let taken = w.player(run, &b).heller;
    assert_eq!(taken, SPOILS);
    strike_down(&mut w, run, &c, &b);
    assert!(w.player(run, &c).heller > SPOILS + BOUNTY);

    w.run_out(run);
    w.bring_home(run, &[a.pubkey(), b.pubkey(), c.pubkey()]);
    assert_eq!(w.pocket(&a.pubkey()), POCKET - PURSE + KEPT - BOUNTY);
    assert_eq!(w.heller(&escrow_address(&run)), 0);
}

#[test]
fn a_hero_a_monster_felled_avenges_nobody() {
    let (mut w, [a, b, _], run) = in_a_row();
    w.set_monsters(run, |monsters| monsters.damage[0] = monsters.health[0]);
    fails_with(w.place_bounty(run, &a, &b), "NoRevenge");
}

/// Puts the bot of the fourth seat beside a hero, on a tile no other hero
/// is nearer to.
fn set_a_bot_on(w: &mut World, run: Pubkey, hero: &Keypair) {
    let map = first_map(RoomSize::Squad);
    let (x, y) = position(w, run, hero);
    let (x, y) = [Direction::Right, Direction::Up, Direction::Down]
        .into_iter()
        .map(|way| way.from(x, y))
        .find(|&(x, y)| !map.is_wall(x, y))
        .unwrap();
    w.set_monsters(run, |monsters| {
        monsters.list[IMPS + 3] = Monster {
            kind: Kind::Bot,
            x,
            y,
            health: BOT_HEALTH,
            ..Default::default()
        };
    });
}

#[test]
fn a_bot_that_fells_a_hunted_hero_collects_nothing() {
    let (mut w, [a, b, c], run) = in_a_row();
    w.place_bounty(run, &a, &c).unwrap();
    set_a_bot_on(&mut w, run, &c);
    for _ in 0..200 {
        if w.monsters(run).is_dead(2) {
            break;
        }
        w.ticks(run, 1);
    }

    // The bounty is still on the head it was put on, and is nobody's.
    let monsters = w.monsters(run);
    assert!(monsters.is_dead(2));
    assert_eq!(monsters.slain_by[2], None);
    assert_eq!(monsters.bounties, [0, 0, BOUNTY, 0, 0, 0, 0, 0]);
    assert_eq!(w.player(run, &a).heller + w.player(run, &b).heller, 0);
    // And there is nobody to avenge the fallen on: no hero struck them
    // down, whether or not the bot has got to the others since.
    assert!(w.place_bounty(run, &c, &a).is_err());

    let vault = w.heller(&vault_address());
    let lent = w.run(run).drop_budget();
    w.run_out(run);
    w.bring_home(run, &[a.pubkey(), b.pubkey(), c.pubkey()]);
    assert_eq!(w.heller(&escrow_address(&run)), 0);
    // It went back to the vault with everything else nobody took home.
    assert!(w.heller(&vault_address()) > vault + lent);
}

#[test]
fn only_a_hero_of_the_same_run_has_a_head_to_put_one_on() {
    let (mut w, [a, _, _], run) = in_a_row();
    let others: [Keypair; 3] = humans();
    w.play(RoomSize::Squad, &others);
    let elsewhere = w.place_bounty(run, &a, &others[1]);
    assert!(elsewhere.is_err());
    assert_eq!(w.monsters(run).bounties, [0; 8]);
}

#[test]
fn heller_that_moves_between_heroes_is_never_made_or_lost() {
    let (mut w, [a, b, c], run) = in_a_row();
    let wallets = [a.pubkey(), b.pubkey(), c.pubkey()];
    assert_eq!(all_heller(&w, run, &wallets), w.supply());
    // A bounty on one head, a hero struck down, revenge on whoever did it,
    // and the third collects all of it and walks out through the toll.
    w.place_bounty(run, &a, &b).unwrap();
    strike_down(&mut w, run, &b, &a);
    w.place_bounty(run, &a, &b).unwrap();
    strike_down(&mut w, run, &c, &b);
    wait_at_the_gate(&mut w, run, &c, 60);
    w.leave_run(run, &c, 0).unwrap();
    w.run_out(run);
    w.bring_home(run, &wallets);
    assert_eq!(all_heller(&w, run, &wallets), w.supply());
}
