mod common;

use {
    common::*,
    pawnished::{NameClaim, RENAME_SLOTS},
};

fn named(w: &World, wallet: &Keypair) -> String {
    w.read::<Profile>(Base, &profile_address(&wallet.pubkey()))
        .name
}

fn is_claimed(w: &World, name: &str) -> bool {
    let claim = w.svm.get_account_for(Base, &name_address(name));
    claim.is_some_and(|account| !account.data.is_empty())
}

#[test]
fn a_wallet_takes_a_name_as_it_wrote_it() {
    let mut w = World::new();
    let [who, _] = humans();
    w.set_name(&who, "Magpie_99").unwrap();
    assert_eq!(named(&w, &who), "Magpie_99");
    let claim: NameClaim = w.read(Base, &name_address("magpie_99"));
    assert_eq!((claim.wallet, claim.payer), (who.pubkey(), w.team.pubkey()));
}

#[test]
fn a_name_belongs_to_one_wallet_whatever_the_case() {
    let mut w = World::new();
    let [first, second] = humans();
    w.set_name(&first, "Kestrel").unwrap();
    assert!(w.set_name(&second, "Kestrel").is_err());
    assert!(w.set_name(&second, "kESTREL").is_err());
    w.set_name(&second, "Kestrel2").unwrap();
    assert_eq!(named(&w, &first), "Kestrel");
}

#[test]
fn a_name_has_three_to_sixteen_plain_letters() {
    let mut w = World::new();
    let [who, _] = humans();
    for bad in [
        "ab",
        "seventeen_letters",
        "two words",
        "héllo",
        "semi;colon",
        "",
    ] {
        fails_with(w.set_name(&who, bad), "BadName");
    }
    w.set_name(&who, "abc").unwrap();
}

#[test]
fn a_name_is_changed_once_a_day_and_the_old_one_is_free_again() {
    let mut w = World::new();
    let [who, other] = humans();
    w.set_name(&who, "First").unwrap();
    fails_with(w.set_name(&who, "Second"), "RenamedToday");
    assert!(is_claimed(&w, "first") && !is_claimed(&w, "second"));

    w.wait_slots(RENAME_SLOTS);
    let had = w.balance(&w.team.pubkey());
    w.set_name(&who, "Second").unwrap();
    assert_eq!(named(&w, &who), "Second");
    assert!(!is_claimed(&w, "first"));
    // The rent of the old claim paid for the new one.
    assert!(had - w.balance(&w.team.pubkey()) < 100_000);
    w.set_name(&other, "First").unwrap();
}

#[test]
fn nobody_keeps_the_name_they_had_or_gives_up_someone_elses() {
    let mut w = World::new();
    let [who, other] = humans();
    w.set_name(&who, "Mine").unwrap();
    w.set_name(&other, "Theirs").unwrap();
    w.wait_slots(RENAME_SLOTS);
    fails_with(w.set_name_giving_up(&who, "Next", None), "NameKept");
    fails_with(
        w.set_name_giving_up(&who, "Next", Some("Theirs")),
        "ConstraintSeeds",
    );
    assert!(is_claimed(&w, "theirs") && is_claimed(&w, "mine"));
}

#[test]
fn nobody_names_a_wallet_that_is_not_theirs() {
    let w = World::new();
    let [who, thief] = humans();
    let named = instruction(
        pawnished::accounts::SetName {
            payer: w.team.pubkey(),
            wallet: who.pubkey(),
            profile: profile_address(&who.pubkey()),
            claim: name_address("Stolen"),
            given_up: None,
            refund: None,
            system_program: anchor_lang::system_program::ID,
        },
        pawnished::instruction::SetName {
            name: "Stolen".into(),
        },
    );
    // The wallet named has to sign, and the thief does not hold its key.
    let team = w.team.insecure_clone();
    let message = solana_message::Message::new(&[named], Some(&team.pubkey()));
    assert!(solana_transaction::Transaction::new_unsigned(message)
        .try_partial_sign(&[&team, &thief], Default::default())
        .is_err());
}
