mod common;

use {
    common::*,
    pawnbound::{
        ALCHEMIST_BREW_FRAGMENTS, ALCHEMIST_MAX_POTIONS, BREW_FRAGMENTS, HASTE_SLOTS,
        HASTE_STEP_SLOTS, MAX_POTIONS, PLAYER_HEALTH, POTION_HEAL, SLIME_HEALTH, STEP_SLOTS,
        STRENGTH_SLOTS,
    },
    Potion::{Haste, Healing, Strength},
};

/// A hero alone in a run, with this many fragments of every colour and
/// this many wounds.
fn carrying(fragments: u8, wounds: u16) -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    w.set_player(run, &host, |player| player.fragments = [fragments; 3]);
    w.set_monsters(run, |monsters| monsters.damage[0] = wounds);
    (w, host, run)
}

#[test]
fn three_fragments_of_a_colour_brew_its_potion() {
    let (mut w, host, run) = carrying(BREW_FRAGMENTS + 1, 35);
    w.brew(run, &host, Healing).unwrap();
    let player = w.player(run, &host);
    // The other colours are still all there.
    assert_eq!(
        player.fragments,
        [1, BREW_FRAGMENTS + 1, BREW_FRAGMENTS + 1]
    );
    assert_eq!(player.potions, 1);
    assert_eq!(w.monsters(run).damage[0], 35 - POTION_HEAL);
    // It is not money: nothing else about the hero changed.
    assert_eq!((player.heller, player.dust), (0, 0));
}

#[test]
fn fragments_of_another_colour_do_not_count() {
    let (mut w, host, run) = carrying(0, 30);
    w.set_player(run, &host, |player| {
        player.fragments = [BREW_FRAGMENTS - 1, 9, 9]
    });
    fails_with(w.brew(run, &host, Healing), "NoFragments");
}

#[test]
fn healing_goes_no_further_than_whole() {
    let (mut w, host, run) = carrying(BREW_FRAGMENTS, 5);
    w.brew(run, &host, Healing).unwrap();
    assert_eq!(w.monsters(run).damage[0], 0);
}

#[test]
fn nobody_wastes_healing_on_a_whole_hero() {
    let (mut w, host, run) = carrying(BREW_FRAGMENTS, 0);
    fails_with(w.brew(run, &host, Healing), "Unhurt");
    assert_eq!(w.player(run, &host).fragments[0], BREW_FRAGMENTS);
}

#[test]
fn haste_makes_steps_a_quarter_shorter_until_it_wears_off() {
    let (mut w, host, run) = carrying(BREW_FRAGMENTS, 0);
    w.brew(run, &host, Haste).unwrap();
    assert_eq!(
        w.player(run, &host).hasted_until_slot,
        w.slot() + HASTE_SLOTS
    );

    let before = w.player(run, &host).next_action_slot.max(w.slot());
    step(&mut w, run, &host, Direction::Right);
    let after = w.player(run, &host).next_action_slot;
    assert_eq!(after - before.max(w.slot()), HASTE_STEP_SLOTS);

    w.wait_slots(HASTE_SLOTS);
    step(&mut w, run, &host, Direction::Left);
    assert_eq!(w.player(run, &host).next_action_slot, w.slot() + STEP_SLOTS);
}

#[test]
fn a_swing_ends_haste() {
    let (mut w, host, run) = slime_at_their_feet();
    w.set_player(run, &host, |player| player.fragments = [BREW_FRAGMENTS; 3]);
    w.brew(run, &host, Haste).unwrap();
    swing(&mut w, run, &host, Direction::Down).unwrap();
    assert_eq!(w.player(run, &host).hasted_until_slot, 0);
}

#[test]
fn strength_doubles_a_blow_to_a_monster_for_a_while() {
    let (mut w, host, run) = slime_at_their_feet();
    w.set_player(run, &host, |player| player.fragments = [BREW_FRAGMENTS; 3]);
    w.brew(run, &host, Strength).unwrap();
    assert_eq!(
        w.player(run, &host).strong_until_slot,
        w.slot() + STRENGTH_SLOTS
    );
    swing(&mut w, run, &host, Direction::Down).unwrap();
    assert_eq!(w.monsters(run).list[NEAR].health, SLIME_HEALTH - 2);
}

#[test]
fn strength_wears_off() {
    let (mut w, host, run) = slime_at_their_feet();
    let now = w.slot();
    w.set_player(run, &host, |player| player.strong_until_slot = now);
    swing(&mut w, run, &host, Direction::Down).unwrap();
    assert_eq!(w.monsters(run).list[NEAR].health, SLIME_HEALTH - 1);
}

#[test]
fn strength_does_nothing_to_another_hero() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    let (x, y) = position(&w, run, &host);
    w.place(run, &guest, (x + 1, y));
    swing(&mut w, run, &host, Direction::Right).unwrap();
    let plain = w.monsters(run).damage[1];

    w.set_monsters(run, |monsters| monsters.damage[1] = 0);
    w.set_player(run, &host, |player| player.fragments = [BREW_FRAGMENTS; 3]);
    w.brew(run, &host, Strength).unwrap();
    swing(&mut w, run, &host, Direction::Right).unwrap();
    assert_eq!(w.monsters(run).damage[1], plain);
}

#[test]
fn a_run_has_room_for_two_potions_of_whatever_kind() {
    let (mut w, host, run) = carrying(BREW_FRAGMENTS, 45);
    w.brew(run, &host, Healing).unwrap();
    w.brew(run, &host, Haste).unwrap();
    fails_with(w.brew(run, &host, Strength), "NoMorePotions");
    let player = w.player(run, &host);
    assert_eq!(
        (player.fragments, player.potions),
        ([0, 0, BREW_FRAGMENTS], MAX_POTIONS)
    );
}

#[test]
fn the_alchemist_brews_with_less_and_once_more() {
    let (mut w, host, run) = carrying(ALCHEMIST_BREW_FRAGMENTS, 49);
    w.set_player(run, &host, |player| player.hero = Hero::Oswin);
    for potion in Potion::ALL {
        w.brew(run, &host, potion).unwrap();
    }
    let player = w.player(run, &host);
    assert_eq!(
        (player.fragments, player.potions),
        ([0; 3], ALCHEMIST_MAX_POTIONS)
    );
    w.set_player(run, &host, |player| player.fragments = [9; 3]);
    fails_with(w.brew(run, &host, Haste), "NoMorePotions");
}

#[test]
fn no_potion_brings_back_the_fallen() {
    let (mut w, host, run) = carrying(BREW_FRAGMENTS, PLAYER_HEALTH);
    fails_with(w.brew(run, &host, Healing), "Dead");
}

#[test]
fn nobody_brews_for_another_hero() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.play(
        RoomSize::Duel,
        &[host.insecure_clone(), guest.insecure_clone()],
    );
    w.set_player(run, &host, |player| player.fragments = [BREW_FRAGMENTS; 3]);

    let mut brew = instruction(
        pawnbound::accounts::BrewPotion {
            session: guest.pubkey(),
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, &host.pubkey()),
        },
        pawnbound::instruction::BrewPotion { potion: Haste },
    );
    brew.accounts.extend(w.players_of(run));
    fails_with(
        w.send_to(TransactionTarget::Ephemeral, brew, &[&guest]),
        "ConstraintHasOne",
    );
}

#[test]
fn nobody_brews_once_time_is_up() {
    let (mut w, host, run) = carrying(BREW_FRAGMENTS, 30);
    w.run_out(run);
    fails_with(w.brew(run, &host, Healing), "NotRunning");
}
