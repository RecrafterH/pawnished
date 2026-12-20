mod common;

use {
    common::*,
    pawnished::{accounts, instruction as ix, CHEST_FRAGMENTS, CHEST_SLOTS, SLIME_DROP_PERCENT},
    Direction::{Down, Up},
};

const DROP: u64 = PURSE * SLIME_DROP_PERCENT / 100;

/// The chest `line_up` puts in the corner of the squad map, and the floor
/// below it.
const CHEST: (u8, u8) = (1, 1);
const BESIDE: (u8, u8) = (1, 2);

/// One hero alone on the squad map, next to a shut chest.
fn by_a_chest() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    assert_eq!(w.monsters(run).chests[0].x, CHEST.0);
    walk_to(&mut w, run, &host, BESIDE);
    (w, host, run)
}

/// Sets to work on the chest next to the hero.
fn start(w: &mut World, run: Pubkey, who: &Keypair) -> Result<(), String> {
    let number = ready(w, run, who);
    w.open_chest(run, who, number)
}

/// Works on its lock until it gives, and takes what is in it.
fn open(w: &mut World, run: Pubkey, who: &Keypair) -> Result<(), String> {
    start(w, run, who)?;
    w.wait_slots(CHEST_SLOTS);
    w.loot_chest(run, who)
}

#[test]
fn the_dice_put_out_the_chests_of_a_run() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play_as_drawn(RoomSize::Squad, &[host]);
    let map = first_map(RoomSize::Squad);
    let chests = w.monsters(run).chests;
    let (out, unused) = chests.split_at(map.chests());
    for (i, chest) in out.iter().enumerate() {
        assert!(map.chest_spots().contains(&(chest.x, chest.y)) && !chest.open);
        let twice = out[..i].iter().any(|o| (o.x, o.y) == (chest.x, chest.y));
        assert!(!twice, "two chests on one place");
    }
    assert!(unused.iter().all(|chest| (chest.x, chest.y) == (0, 0)));
}

#[test]
fn a_chest_holds_the_dust_of_a_slime_and_fragments_of_one_colour() {
    let (mut w, host, run) = by_a_chest();
    open(&mut w, run, &host).unwrap();

    let player = w.player(run, &host);
    assert_eq!(player.pouch(), DROP);
    let mut held = player.fragments;
    held.sort();
    assert_eq!(held, [0, 0, CHEST_FRAGMENTS]);
    assert!(w.monsters(run).chests[0].open);
}

#[test]
fn it_holds_more_for_whoever_has_borrowed() {
    let (mut w, host, run) = by_a_chest();
    w.set_player(run, &host, |player| player.borrowed = PURSE);
    open(&mut w, run, &host).unwrap();
    assert_eq!(w.player(run, &host).pouch(), 2 * DROP);
}

#[test]
fn a_chest_is_opened_once() {
    let (mut w, host, run) = by_a_chest();
    open(&mut w, run, &host).unwrap();
    fails_with(start(&mut w, run, &host), "NoChest");
    assert_eq!(w.player(run, &host).pouch(), DROP);
}

#[test]
fn nobody_opens_one_from_two_steps_away() {
    let (mut w, host, run) = by_a_chest();
    step(&mut w, run, &host, Down);
    fails_with(start(&mut w, run, &host), "NoChest");
}

#[test]
fn it_pays_nothing_before_its_lock_has_given() {
    let (mut w, host, run) = by_a_chest();
    start(&mut w, run, &host).unwrap();
    assert_eq!(w.player(run, &host).pouch(), 0);
    assert!(!w.monsters(run).chests[0].open);

    w.wait_slots(CHEST_SLOTS / 2);
    fails_with(w.loot_chest(run, &host), "TooSoon");
    w.wait_slots(CHEST_SLOTS / 2);
    w.loot_chest(run, &host).unwrap();
    assert_eq!(w.player(run, &host).pouch(), DROP);
}

#[test]
fn a_blow_breaks_the_heros_hold_on_it() {
    let (mut w, host, run) = by_a_chest();
    start(&mut w, run, &host).unwrap();
    w.set_monsters(run, |monsters| monsters.damage[0] += 1);
    w.wait_slots(CHEST_SLOTS);
    fails_with(w.loot_chest(run, &host), "Interrupted");

    // The chest is still there for another try.
    open(&mut w, run, &host).unwrap();
    assert_eq!(w.player(run, &host).pouch(), DROP);
}

#[test]
fn whoever_does_something_else_lets_go_of_it() {
    let (mut w, host, run) = by_a_chest();
    fails_with(w.loot_chest(run, &host), "NotOpening");

    start(&mut w, run, &host).unwrap();
    step(&mut w, run, &host, Down);
    step(&mut w, run, &host, Up);
    fails_with(w.loot_chest(run, &host), "NotOpening");
    assert_eq!(w.player(run, &host).pouch(), 0);
}

#[test]
fn of_two_at_one_chest_the_quicker_has_it() {
    let mut w = World::new();
    let [first, second] = humans();
    let run = w.play(
        RoomSize::Squad,
        &[first.insecure_clone(), second.insecure_clone()],
    );
    w.place(run, &first, BESIDE);
    w.place(run, &second, (CHEST.0 + 1, CHEST.1));
    start(&mut w, run, &first).unwrap();
    start(&mut w, run, &second).unwrap();
    w.wait_slots(CHEST_SLOTS);

    w.loot_chest(run, &second).unwrap();
    fails_with(w.loot_chest(run, &first), "NoChest");
    assert_eq!(w.player(run, &first).pouch(), 0);
}

#[test]
fn opening_takes_a_second_and_a_half() {
    let (mut w, host, run) = by_a_chest();
    let number = ready(&mut w, run, &host);
    w.open_chest(run, &host, number).unwrap();
    let busy_until = w.slot() + CHEST_SLOTS;
    assert_eq!(w.player(run, &host).next_action_slot, busy_until);

    w.svm.warp_to_slot(busy_until - CHEST_SLOTS / 2);
    fails_with(w.step(run, &host, Down, number + 1), "TooSoon");
    w.svm.warp_to_slot(busy_until);
    w.step(run, &host, Down, number + 1).unwrap();
}

#[test]
fn nothing_walks_through_a_chest_open_or_shut() {
    let (mut w, host, run) = by_a_chest();
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Up, number), "Blocked");

    open(&mut w, run, &host).unwrap();
    let number = ready(&mut w, run, &host);
    fails_with(w.step(run, &host, Up, number), "Blocked");
    assert_eq!(position(&w, run, &host), BESIDE);

    // A place the dice left empty is floor like any other.
    let map = first_map(RoomSize::Squad);
    let (x, y) = map.chest_spots()[map.chests()];
    assert!(!w.monsters(run).is_solid(map, x, y));
    assert!(w.monsters(run).is_solid(map, CHEST.0, CHEST.1));
}

#[test]
fn the_fallen_open_nothing() {
    let (mut w, host, run) = by_a_chest();
    w.set_monsters(run, |monsters| monsters.damage[0] = HOST_HEALTH);
    fails_with(start(&mut w, run, &host), "Dead");
}

#[test]
fn nobody_opens_a_chest_for_someone_else() {
    let (mut w, host, run) = by_a_chest();
    let thief = Keypair::new();
    let mut open = instruction(
        accounts::OpenChest {
            session: thief.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        ix::OpenChest { number: 1_000 },
    );
    open.accounts.extend(w.players_of(run));
    fails_with(w.send_to(Ephemeral, open, &[&thief]), "ConstraintHasOne");
}
