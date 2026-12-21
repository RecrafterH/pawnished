mod common;

use {
    common::*,
    pawnished::{accounts, instruction as ix},
};

#[test]
fn creating_a_run_seats_the_host() {
    let mut w = World::new();
    let host = Keypair::new();
    let address = w.create(&host, RoomSize::Squad, PURSE).unwrap();

    let run: Run = w.read(Base, &address);
    assert_eq!(run.host, host.pubkey());
    assert_eq!(run.phase, Phase::Lobby);
    assert_eq!(run.purse, PURSE);
    assert_eq!(run.seats[0], host.pubkey());
    assert_eq!(run.humans(), 1);

    let player: PlayerState = w.read(Base, &player_address(&address, &host.pubkey()));
    assert_eq!(
        (player.run, player.seat, player.hero),
        (address, 0, Hero::Garrick)
    );
}

#[test]
fn only_the_three_purses_are_allowed() {
    let mut w = World::new();
    for purse in [0, 1, 11 * pawnished::HELLER, u64::MAX] {
        fails_with(
            w.create(&Keypair::new(), RoomSize::Solo, purse).map(|_| ()),
            "BadPurse",
        );
    }
    for purse in pawnished::PURSES {
        w.create(&Keypair::new(), RoomSize::Solo, purse).unwrap();
    }
}

#[test]
fn a_room_holds_exactly_its_seats() {
    for (room, seats) in [
        (RoomSize::Solo, 1),
        (RoomSize::Duel, 2),
        (RoomSize::Squad, 4),
        (RoomSize::Full, 8),
    ] {
        let mut w = World::new();
        let run = w.create(&Keypair::new(), room, PURSE).unwrap();
        for _ in 1..seats {
            w.join(run, &Keypair::new()).unwrap();
        }
        fails_with(w.join(run, &Keypair::new()), "RoomFull");
        assert_eq!(w.read::<Run>(Base, &run).humans(), seats);
    }
}

#[test]
fn a_guest_only_sits_down_for_the_purse_they_agreed_to() {
    let mut w = World::new();
    let [host, guest] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    fails_with(w.join_for(run, &guest, 2 * PURSE), "PurseChanged");
    assert_eq!(w.pocket(&guest.pubkey()), POCKET);
    w.join_for(run, &guest, PURSE).unwrap();
}

#[test]
fn nobody_sits_twice() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    fails_with(w.join(run, &host), "already in use");
    assert_eq!(w.read::<Run>(Base, &run).humans(), 1);
}

/// Anchor 1.2.2 handles addresses that already hold lamports, so sending dust
/// to a seat or a room in advance must not lock anyone out.
#[test]
fn dust_on_an_address_does_not_block_it() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let run = run_address(&host.pubkey(), 1);
    for address in [
        run,
        player_address(&run, &host.pubkey()),
        player_address(&run, &guest.pubkey()),
    ] {
        w.svm.airdrop(&address, 1_000_000).unwrap();
    }
    w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    assert_eq!(w.read::<Run>(Base, &run).humans(), 2);
}

#[test]
fn nobody_can_empty_another_players_seat() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let (host, troll) = (Keypair::new(), Keypair::new());
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.join(run, &troll).unwrap();

    // Their own coins for someone else's seat are refused on the coins.
    let mixed = w.send(
        accounts::LeaveLobby {
            player: player_address(&run, &host.pubkey()),
            ..w.leaving(run, &troll.pubkey(), team)
        },
        ix::LeaveLobby {},
        &troll,
    );
    fails_with(mixed, "ConstraintTokenOwner");
    // Everything of the seat's own, signed by someone else, on the seat.
    fails_with(w.leave_for(run, &host.pubkey(), &troll), "NotYourSeat");
    assert_eq!(w.read::<Run>(Base, &run).humans(), 2);
}

#[test]
fn the_host_can_start_early() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let address = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.join(address, &guest).unwrap();
    w.start(address, &host).unwrap();

    let run: Run = w.read(Base, &address);
    assert_eq!(run.phase, Phase::Starting);
    assert_eq!(run.humans(), 2);

    fails_with(w.start(address, &host), "AlreadyStarted");
    // The run now belongs to the delegation program, so the lobby is shut.
    fails_with(
        w.join(address, &Keypair::new()),
        "AccountOwnedByWrongProgram",
    );
    let team = w.team.pubkey();
    fails_with(w.leave(address, &guest, team), "AccountOwnedByWrongProgram");
}

#[test]
fn a_full_duel_can_be_started_by_the_guest() {
    let mut w = World::new();
    let guest = Keypair::new();
    let address = w.create(&Keypair::new(), RoomSize::Duel, PURSE).unwrap();
    w.join(address, &guest).unwrap();
    w.start(address, &guest).unwrap();

    assert_eq!(w.read::<Run>(Base, &address).phase, Phase::Starting);
}

#[test]
fn a_missing_host_cannot_block_the_room() {
    let mut w = World::new();
    let guest = Keypair::new();
    let run = w.create(&Keypair::new(), RoomSize::Squad, PURSE).unwrap();
    w.join(run, &guest).unwrap();

    w.wait_seconds(pawnished::LOBBY_SECONDS - 1);
    fails_with(w.start(run, &guest), "NotReady");
    w.wait_seconds(1);
    w.start(run, &guest).unwrap();
}

#[test]
fn leaving_frees_the_seat_and_hands_over_the_host() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let (host, guest, third) = (Keypair::new(), Keypair::new(), Keypair::new());
    let address = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.join(address, &guest).unwrap();
    w.leave(address, &host, team).unwrap();

    let run: Run = w.read(Base, &address);
    assert_eq!(run.host, guest.pubkey());
    assert_eq!(run.seats[0], Pubkey::default());
    assert!(w.balance(&player_address(&address, &host.pubkey())) == 0);

    w.join(address, &third).unwrap();
    assert_eq!(w.read::<Run>(Base, &address).seats[0], third.pubkey());
}

#[test]
fn the_last_one_out_closes_the_room_and_the_rent_returns() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let host = Keypair::new();
    let before = w.balance(&team);
    let run = w.create(&host, RoomSize::Solo, PURSE).unwrap();

    fails_with(w.leave(run, &host, host.pubkey()), "WrongRentPayer");
    w.leave(run, &host, team).unwrap();

    assert!(w.balance(&run) == 0);
    // Two landed and one failed transaction, two signatures each. The
    // host's contract with the Usurer, their record and their bag stay, and
    // the rent of all three with them.
    let fees = 3 * 2 * 5_000;
    let kept = w.balance(&contract_address(&host.pubkey(), Hero::Garrick))
        + w.balance(&record_address(&host.pubkey()))
        + w.balance(&bag_address(&host.pubkey()));
    assert_eq!(w.balance(&team), before - fees - kept);
}

#[test]
fn rent_returns_to_whoever_paid_it() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let (host, guest, sponsor) = (Keypair::new(), Keypair::new(), Keypair::new());
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();

    // Someone else pays for the guest's seat.
    w.svm.airdrop(&sponsor.pubkey(), 1_000_000_000).unwrap();
    let team_key = std::mem::replace(&mut w.team, sponsor.insecure_clone());
    w.join(run, &guest).unwrap();
    w.team = team_key;
    w.leave(run, &host, team).unwrap();

    let seat = player_address(&run, &guest.pubkey());
    let run_rent = [run, monsters_address(&run), escrow_address(&run)]
        .map(|account| w.balance(&account))
        .iter()
        .sum::<u64>();
    let seat_rent = w.balance(&seat);
    let team_before = w.balance(&team);
    let sponsor_before = w.balance(&sponsor.pubkey());

    // The guest is the last one out, so this closes the seat and the room.
    let honest = w.leaving(run, &guest.pubkey(), team);
    let leave = |player_rent, run_rent| accounts::LeaveLobby {
        player_rent,
        run_rent,
        ..honest
    };
    for wrong in [leave(team, team), leave(sponsor.pubkey(), sponsor.pubkey())] {
        fails_with(w.send(wrong, ix::LeaveLobby {}, &guest), "WrongRentPayer");
    }
    w.send(leave(sponsor.pubkey(), team), ix::LeaveLobby {}, &guest)
        .unwrap();

    // The team paid the fees of these three transactions, two signatures each.
    let fees = 3 * 2 * 5_000;
    assert_eq!(w.balance(&team), team_before + run_rent - fees);
    assert_eq!(w.balance(&sponsor.pubkey()), sponsor_before + seat_rent);
}

#[test]
fn a_hero_is_played_by_the_key_their_wallet_named() {
    let mut w = World::new();
    let [owner, key, thief] = humans();
    let run = w
        .create_with(&owner, RoomSize::Squad, PURSE, key.pubkey())
        .unwrap();
    let player = player_address(&run, &owner.pubkey());
    let wallet_heller = w.heller_address(&owner.pubkey());

    // The key speaks for the host: it may close the lobby at once.
    let team = w.team.insecure_clone();
    let honest = w.starting(run, key.pubkey());
    let start = |caller: &Keypair, seat| {
        let accounts = accounts::StartRun {
            caller: caller.pubkey(),
            player: seat,
            ..honest
        };
        instruction(accounts, ix::StartRun {})
    };
    for (caller, seat) in [(&key, None), (&thief, Some(player))] {
        let begun = w.send_to(Base, start(caller, seat), &[&team, caller]);
        fails_with(begun, "NotReady");
    }
    w.send_to(Base, start(&key, Some(player)), &[&team, &key])
        .unwrap();
    w.delegate(run, player).unwrap();
    w.begin(run, &[player]).unwrap();

    // In the run the key plays, and the wallet that owns the hero does not.
    let step = |by: &Keypair| {
        instruction(
            accounts::MovePlayer {
                session: by.pubkey(),
                run,
                monsters: monsters_address(&run),
                player,
            },
            ix::MovePlayer {
                direction: Direction::Right,
                number: 1,
            },
        )
    };
    for other in [&owner, &thief] {
        fails_with(
            w.send_to(Ephemeral, step(other), &[other]),
            "ConstraintHasOne",
        );
    }
    w.send_to(Ephemeral, step(&key), &[&key]).unwrap();

    // What the run pays goes to the wallet, wherever the key would like it.
    w.run_out(run);
    w.settle(run).unwrap();
    w.settle_player(run, &owner.pubkey()).unwrap();
    let stolen = w.put_heller_account(&key.pubkey());
    let honest = w.closing(run, &owner.pubkey(), team.pubkey());
    let robbed = accounts::ClosePlayer {
        wallet_heller: stolen,
        ..w.closing(run, &owner.pubkey(), team.pubkey())
    };
    fails_with(w.close_with(robbed), "ConstraintTokenOwner");
    w.close_with(honest).unwrap();
    assert!(w.heller(&wallet_heller) > 0);
}

#[test]
fn the_key_or_its_wallet_gives_up_the_seat_and_the_purse_goes_home() {
    let mut w = World::new();
    let [host, guest, key, thief] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    let wallet_heller = w.heller_address(&guest.pubkey());
    let pocket = w.put_heller_account(&key.pubkey());
    let honest = w.leaving(run, &guest.pubkey(), w.team.pubkey());
    let leave = |by: &Keypair, to| accounts::LeaveLobby {
        leaver: by.pubkey(),
        wallet_heller: to,
        ..honest
    };

    w.join_with(run, &guest, PURSE, key.pubkey()).unwrap();
    assert_eq!(w.pocket(&guest.pubkey()), POCKET - PURSE);
    // Not anyone, and not into the key's own pocket.
    let refused = w.send(leave(&thief, wallet_heller), ix::LeaveLobby {}, &thief);
    fails_with(refused, "NotYourSeat");
    let refused = w.send(leave(&key, pocket), ix::LeaveLobby {}, &key);
    fails_with(refused, "ConstraintTokenOwner");
    w.send(leave(&key, wallet_heller), ix::LeaveLobby {}, &key)
        .unwrap();
    assert_eq!(w.pocket(&guest.pubkey()), POCKET);

    // A wallet that has lost its key takes the purse back itself.
    w.join_with(run, &guest, PURSE, key.pubkey()).unwrap();
    w.send(leave(&guest, wallet_heller), ix::LeaveLobby {}, &guest)
        .unwrap();
    assert_eq!(w.pocket(&guest.pubkey()), POCKET);
}

#[test]
fn nobody_else_sends_a_hero_out_of_a_lobby_that_is_still_waiting() {
    let mut w = World::new();
    let [host, stranger] = humans();
    let run = w.create(&host, RoomSize::Duel, PURSE).unwrap();
    w.wait_seconds(pawnished::LOBBY_ABANDONED_SECONDS - 1);
    fails_with(w.leave_for(run, &host.pubkey(), &stranger), "NotYourSeat");
}

#[test]
fn a_lobby_walked_away_from_is_emptied_by_anyone_and_the_purses_go_home() {
    let mut w = World::new();
    let [host, guest] = humans();
    let stranger = Keypair::new();
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.join(run, &guest).unwrap();
    w.wait_seconds(pawnished::LOBBY_ABANDONED_SECONDS);
    for wallet in [host.pubkey(), guest.pubkey()] {
        w.leave_for(run, &wallet, &stranger).unwrap();
        assert_eq!(w.pocket(&wallet), POCKET);
    }
    // The last one out closed the room, and the stranger took nothing.
    assert_eq!(w.balance(&run), 0);
    assert_eq!(w.pocket(&stranger.pubkey()), 0);
}
