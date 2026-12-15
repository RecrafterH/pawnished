use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    pawnbound::{accounts, instruction as ix, Hero, Phase, PlayerState, RoomSize, Run},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const PURSE: u64 = 25 * pawnbound::HELLER;

/// A test world. `team` pays every fee, as on devnet: players own no SOL.
struct World {
    svm: LiteSVM,
    team: Keypair,
}

impl World {
    fn new() -> Self {
        let mut svm = LiteSVM::new();
        let bytes = include_bytes!(concat!(
            env!("CARGO_TARGET_TMPDIR"),
            "/../deploy/pawnbound.so"
        ));
        svm.add_program(pawnbound::id(), bytes).unwrap();
        let team = Keypair::new();
        svm.airdrop(&team.pubkey(), 10_000_000_000).unwrap();
        World { svm, team }
    }

    /// Sends one instruction. A failure comes back with the program logs.
    fn send(
        &mut self,
        accounts: impl ToAccountMetas,
        data: impl InstructionData,
        signer: &Keypair,
    ) -> Result<(), String> {
        let instruction = Instruction::new_with_bytes(
            pawnbound::id(),
            &data.data(),
            accounts.to_account_metas(None),
        );
        self.svm.expire_blockhash();
        let message = Message::new_with_blockhash(
            &[instruction],
            Some(&self.team.pubkey()),
            &self.svm.latest_blockhash(),
        );
        let tx =
            VersionedTransaction::try_new(VersionedMessage::Legacy(message), &[&self.team, signer])
                .unwrap();
        self.svm
            .send_transaction(tx)
            .map(|_| ())
            .map_err(|e| format!("{:?}\n{}", e.err, e.meta.logs.join("\n")))
    }

    fn create(&mut self, host: &Keypair, room: RoomSize, purse: u64) -> Result<Pubkey, String> {
        let run = run_address(&host.pubkey(), 1);
        self.send(
            accounts::CreateRun {
                payer: self.team.pubkey(),
                wallet: host.pubkey(),
                run,
                player: player_address(&run, &host.pubkey()),
                system_program: system_program::ID,
            },
            ix::CreateRun {
                run_id: 1,
                room,
                purse,
                hero: Hero::Garrick,
            },
            host,
        )?;
        Ok(run)
    }

    fn join(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
        self.send(
            accounts::JoinRun {
                payer: self.team.pubkey(),
                wallet: who.pubkey(),
                run,
                player: player_address(&run, &who.pubkey()),
                system_program: system_program::ID,
            },
            ix::JoinRun { hero: Hero::Wren },
            who,
        )
    }

    fn leave(&mut self, run: Pubkey, who: &Keypair, rent_to: Pubkey) -> Result<(), String> {
        self.send(
            accounts::LeaveLobby {
                wallet: who.pubkey(),
                run,
                player: player_address(&run, &who.pubkey()),
                player_rent: rent_to,
                run_rent: rent_to,
            },
            ix::LeaveLobby {},
            who,
        )
    }

    fn start(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
        self.send(
            accounts::StartRun {
                caller: who.pubkey(),
                run,
            },
            ix::StartRun {},
            who,
        )
    }

    fn now(&self) -> i64 {
        self.svm.get_sysvar::<Clock>().unix_timestamp
    }

    fn wait(&mut self, seconds: i64) {
        let mut clock: Clock = self.svm.get_sysvar();
        clock.unix_timestamp += seconds;
        self.svm.set_sysvar(&clock);
    }

    fn read<T: AccountDeserialize>(&self, address: &Pubkey) -> T {
        let account = self.svm.get_account(address).expect("account exists");
        T::try_deserialize(&mut account.data.as_slice()).unwrap()
    }

    fn gone(&self, address: &Pubkey) -> bool {
        self.svm
            .get_account(address)
            .is_none_or(|a| a.lamports == 0)
    }
}

fn run_address(creator: &Pubkey, run_id: u64) -> Pubkey {
    Pubkey::find_program_address(
        &[pawnbound::RUN_SEED, creator.as_ref(), &run_id.to_le_bytes()],
        &pawnbound::id(),
    )
    .0
}

fn player_address(run: &Pubkey, wallet: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[pawnbound::PLAYER_SEED, run.as_ref(), wallet.as_ref()],
        &pawnbound::id(),
    )
    .0
}

#[track_caller]
fn fails_with(result: Result<(), String>, name: &str) {
    let logs = result.expect_err("should have failed");
    assert!(logs.contains(name), "expected {name}, got:\n{logs}");
}

#[test]
fn creating_a_run_seats_the_host() {
    let mut w = World::new();
    let host = Keypair::new();
    let address = w.create(&host, RoomSize::Squad, PURSE).unwrap();

    let run: Run = w.read(&address);
    assert_eq!(run.host, host.pubkey());
    assert_eq!(run.phase, Phase::Lobby);
    assert_eq!(run.purse, PURSE);
    assert_eq!(run.seats[0], host.pubkey());
    assert_eq!(run.humans(), 1);

    let player: PlayerState = w.read(&player_address(&address, &host.pubkey()));
    assert_eq!(
        (player.run, player.seat, player.hero),
        (address, 0, Hero::Garrick)
    );
}

#[test]
fn only_the_three_purses_are_allowed() {
    let mut w = World::new();
    for purse in [0, 1, 11 * pawnbound::HELLER, u64::MAX] {
        fails_with(
            w.create(&Keypair::new(), RoomSize::Solo, purse).map(|_| ()),
            "BadPurse",
        );
    }
    for purse in pawnbound::PURSES {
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
        assert_eq!(w.read::<Run>(&run).humans(), seats);
    }
}

#[test]
fn nobody_sits_twice() {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    fails_with(w.join(run, &host), "already in use");
    assert_eq!(w.read::<Run>(&run).humans(), 1);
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
    assert_eq!(w.read::<Run>(&run).humans(), 2);
}

#[test]
fn nobody_can_empty_another_players_seat() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let (host, troll) = (Keypair::new(), Keypair::new());
    let run = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.join(run, &troll).unwrap();

    let result = w.send(
        accounts::LeaveLobby {
            wallet: troll.pubkey(),
            run,
            player: player_address(&run, &host.pubkey()),
            player_rent: team,
            run_rent: team,
        },
        ix::LeaveLobby {},
        &troll,
    );
    fails_with(result, "ConstraintSeeds");
    assert_eq!(w.read::<Run>(&run).humans(), 2);
}

#[test]
fn the_host_can_start_early() {
    let mut w = World::new();
    let (host, guest) = (Keypair::new(), Keypair::new());
    let address = w.create(&host, RoomSize::Squad, PURSE).unwrap();
    w.join(address, &guest).unwrap();
    w.start(address, &host).unwrap();

    let run: Run = w.read(&address);
    assert_eq!(run.phase, Phase::Running);
    assert_eq!(run.humans(), 2);
    assert_eq!(run.ends_at, w.now() + 300);

    fails_with(w.start(address, &host), "AlreadyStarted");
    fails_with(w.join(address, &Keypair::new()), "AlreadyStarted");
    let team = w.team.pubkey();
    fails_with(w.leave(address, &guest, team), "AlreadyStarted");
}

#[test]
fn a_full_duel_can_be_started_by_the_guest() {
    let mut w = World::new();
    let guest = Keypair::new();
    let address = w.create(&Keypair::new(), RoomSize::Duel, PURSE).unwrap();
    w.join(address, &guest).unwrap();
    w.start(address, &guest).unwrap();

    let run: Run = w.read(&address);
    assert_eq!(run.ends_at, w.now() + 180);
}

#[test]
fn a_missing_host_cannot_block_the_room() {
    let mut w = World::new();
    let guest = Keypair::new();
    let run = w.create(&Keypair::new(), RoomSize::Squad, PURSE).unwrap();
    w.join(run, &guest).unwrap();

    w.wait(pawnbound::LOBBY_SECONDS - 1);
    fails_with(w.start(run, &guest), "NotReady");
    w.wait(1);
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

    let run: Run = w.read(&address);
    assert_eq!(run.host, guest.pubkey());
    assert_eq!(run.seats[0], Pubkey::default());
    assert!(w.gone(&player_address(&address, &host.pubkey())));

    w.join(address, &third).unwrap();
    assert_eq!(w.read::<Run>(&address).seats[0], third.pubkey());
}

#[test]
fn the_last_one_out_closes_the_room_and_the_rent_returns() {
    let mut w = World::new();
    let team = w.team.pubkey();
    let host = Keypair::new();
    let before = w.svm.get_balance(&team).unwrap();
    let run = w.create(&host, RoomSize::Solo, PURSE).unwrap();

    fails_with(w.leave(run, &host, host.pubkey()), "WrongRentPayer");
    w.leave(run, &host, team).unwrap();

    assert!(w.gone(&run));
    // Two landed and one failed transaction, two signatures each.
    let fees = 3 * 2 * 5_000;
    assert_eq!(w.svm.get_balance(&team).unwrap(), before - fees);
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
    let run_rent = w.svm.get_balance(&run).unwrap();
    let seat_rent = w.svm.get_balance(&seat).unwrap();
    let team_before = w.svm.get_balance(&team).unwrap();
    let sponsor_before = w.svm.get_balance(&sponsor.pubkey()).unwrap();

    // The guest is the last one out, so this closes the seat and the room.
    let leave = |player_rent, run_rent| accounts::LeaveLobby {
        wallet: guest.pubkey(),
        run,
        player: seat,
        player_rent,
        run_rent,
    };
    for wrong in [leave(team, team), leave(sponsor.pubkey(), sponsor.pubkey())] {
        fails_with(w.send(wrong, ix::LeaveLobby {}, &guest), "WrongRentPayer");
    }
    w.send(leave(sponsor.pubkey(), team), ix::LeaveLobby {}, &guest)
        .unwrap();

    // The team paid the fees of these three transactions, two signatures each.
    let fees = 3 * 2 * 5_000;
    assert_eq!(
        w.svm.get_balance(&team).unwrap(),
        team_before + run_rent - fees
    );
    assert_eq!(
        w.svm.get_balance(&sponsor.pubkey()).unwrap(),
        sponsor_before + seat_rent
    );
}
