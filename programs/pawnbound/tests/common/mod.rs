//! A small world for the tests: Solana and the rollup in one process, with a
//! clock we control. `team` pays every fee, as on devnet: players own no SOL.

#![allow(dead_code, unused_imports)]

use {
    anchor_lang::{
        prelude::Clock,
        solana_program::{instruction::Instruction, system_program},
        InstructionData, ToAccountMetas,
    },
    ephemeral_rollups_sdk::{
        cpi::DELEGATION_PROGRAM_ID,
        pda::{DELEGATE_BUFFER_TAG, DELEGATION_METADATA_TAG, DELEGATION_RECORD_TAG},
    },
    magicsvm::MagicSVM,
    pawnbound::{accounts, instruction as ix},
    solana_message::{Message, VersionedMessage},
    solana_transaction::versioned::VersionedTransaction,
};

pub use {
    anchor_lang::{
        prelude::{AccountMeta, Pubkey},
        AccountDeserialize,
    },
    magicsvm::TransactionTarget::{self, Base, Ephemeral},
    pawnbound::{map::Map, Direction, Hero, Monsters, Phase, PlayerState, Region, RoomSize, Run},
    solana_keypair::Keypair,
    solana_signer::Signer,
};

pub const PURSE: u64 = 25 * pawnbound::HELLER;

pub struct World {
    pub svm: MagicSVM,
    pub team: Keypair,
    /// Compute units of the last transaction that went through.
    pub last_cost: u64,
}

impl World {
    pub fn new() -> Self {
        let mut svm = MagicSVM::new();
        svm.add_program_from_file(pawnbound::id(), "../../target/localnet/pawnbound.so")
            .expect("build first, see Anchor.toml");
        let team = Keypair::new();
        svm.airdrop(&team.pubkey(), 10_000_000_000).unwrap();
        svm.warp_to_slot(1_000);
        World {
            svm,
            team,
            last_cost: 0,
        }
    }

    /// Sends one instruction to Solana, with the team paying the fee. A
    /// failure comes back with the program logs.
    pub fn send(
        &mut self,
        accounts: impl ToAccountMetas,
        data: impl InstructionData,
        signer: &Keypair,
    ) -> Result<(), String> {
        let team = self.team.insecure_clone();
        let instruction = instruction(accounts, data);
        if signer.pubkey() == team.pubkey() {
            self.send_to(Base, instruction, &[&team])
        } else {
            self.send_to(Base, instruction, &[&team, signer])
        }
    }

    pub fn send_to(
        &mut self,
        target: TransactionTarget,
        instruction: Instruction,
        signers: &[&Keypair],
    ) -> Result<(), String> {
        self.svm.expire_blockhash_for(target);
        let message = Message::new_with_blockhash(
            &[instruction],
            Some(&signers[0].pubkey()),
            &self.svm.latest_blockhash_for(target),
        );
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(message), signers).unwrap();
        self.svm
            .send_transaction_to(target, tx)
            .map(|meta| self.last_cost = meta.compute_units_consumed)
            .map_err(|e| format!("{:?}\n{}", e.err, e.meta.logs.join("\n")))
    }

    pub fn create(&mut self, host: &Keypair, room: RoomSize, purse: u64) -> Result<Pubkey, String> {
        let run = run_address(&host.pubkey(), 1);
        self.send(
            accounts::CreateRun {
                payer: self.team.pubkey(),
                wallet: host.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &host.pubkey()),
                system_program: system_program::ID,
            },
            ix::CreateRun {
                run_id: 1,
                room,
                region: Region::Europe,
                purse,
                hero: Hero::Garrick,
            },
            host,
        )?;
        Ok(run)
    }

    pub fn join(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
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

    pub fn leave(&mut self, run: Pubkey, who: &Keypair, rent_to: Pubkey) -> Result<(), String> {
        self.send(
            accounts::LeaveLobby {
                wallet: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
                player_rent: rent_to,
                run_rent: rent_to,
            },
            ix::LeaveLobby {},
            who,
        )
    }

    pub fn start(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
        let monsters = monsters_address(&run);
        let [buffer_run, delegation_record_run, delegation_metadata_run] = handover(&run);
        let [buffer_monsters, delegation_record_monsters, delegation_metadata_monsters] =
            handover(&monsters);
        self.send(
            accounts::StartRun {
                payer: self.team.pubkey(),
                caller: who.pubkey(),
                buffer_run,
                delegation_record_run,
                delegation_metadata_run,
                run,
                buffer_monsters,
                delegation_record_monsters,
                delegation_metadata_monsters,
                monsters,
                owner_program: pawnbound::id(),
                delegation_program: DELEGATION_PROGRAM_ID,
                system_program: system_program::ID,
            },
            ix::StartRun {},
            who,
        )
    }

    /// The team moves a player to the rollup; the player signs nothing.
    pub fn delegate(&mut self, run: Pubkey, player: Pubkey) -> Result<(), String> {
        let team = self.team.insecure_clone();
        let [buffer_player, delegation_record_player, delegation_metadata_player] =
            handover(&player);
        self.send(
            accounts::DelegatePlayer {
                payer: team.pubkey(),
                run,
                buffer_player,
                delegation_record_player,
                delegation_metadata_player,
                player,
                owner_program: pawnbound::id(),
                delegation_program: DELEGATION_PROGRAM_ID,
                system_program: system_program::ID,
            },
            ix::DelegatePlayer {},
            &team,
        )
    }

    /// Sent by a stranger without any SOL: the rollup charges no fees.
    pub fn begin(&mut self, run: Pubkey, players: &[Pubkey]) -> Result<(), String> {
        let monsters = monsters_address(&run);
        let mut begin = instruction(accounts::BeginRun { run, monsters }, ix::BeginRun {});
        begin
            .accounts
            .extend(players.iter().map(|p| AccountMeta::new(*p, false)));
        self.send_to(Ephemeral, begin, &[&Keypair::new()])
    }

    /// A run that is being played, with one human per keypair.
    pub fn play(&mut self, room: RoomSize, humans: &[Keypair]) -> Pubkey {
        let run = self.create(&humans[0], room, PURSE).unwrap();
        for guest in &humans[1..] {
            self.join(run, guest).unwrap();
        }
        self.start(run, &humans[0]).unwrap();
        let players: Vec<_> = humans
            .iter()
            .map(|h| player_address(&run, &h.pubkey()))
            .collect();
        for player in &players {
            self.delegate(run, *player).unwrap();
        }
        self.begin(run, &players).unwrap();
        run
    }

    pub fn step(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        direction: Direction,
        number: u32,
    ) -> Result<(), String> {
        let step = instruction(
            accounts::MovePlayer {
                wallet: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::MovePlayer { direction, number },
        );
        self.send_to(Ephemeral, step, &[who])
    }

    pub fn attack(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        direction: Direction,
        number: u32,
    ) -> Result<(), String> {
        let mut attack = instruction(
            accounts::Attack {
                wallet: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::Attack { direction, number },
        );
        attack.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, attack, &[who])
    }

    /// Sent by a stranger, like `begin`.
    pub fn tick(&mut self, run: Pubkey) -> Result<(), String> {
        let monsters = monsters_address(&run);
        let mut tick = instruction(accounts::TickRun { run, monsters }, ix::TickRun {});
        tick.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, tick, &[&Keypair::new()])
    }

    /// Plays the monsters' next tick, waiting for it if it isn't due yet,
    /// `count` times. Checks after each that the dungeon still makes sense.
    pub fn ticks(&mut self, run: Pubkey, count: u32) {
        for _ in 0..count {
            let state: Run = self.read(Ephemeral, &run);
            let began = state.ends_at_slot - state.room.run_slots();
            let done = self.monsters(run).ticks;
            let due = began + (done as u64 + 1) * pawnbound::TICK_SLOTS;
            if self.slot() < due {
                self.svm.warp_to_slot(due);
            }
            self.tick(run).unwrap();

            let monsters = self.monsters(run);
            assert!(monsters.ticks > done);
            let map = Map::of(state.room);
            let alive: Vec<_> = monsters.list.iter().filter(|m| m.health > 0).collect();
            for (i, m) in alive.iter().enumerate() {
                assert!(!map.is_wall(m.x, m.y), "a monster is in a wall");
                let shared = alive[..i].iter().any(|o| (o.x, o.y) == (m.x, m.y));
                assert!(!shared, "two monsters share a tile");
            }
        }
    }

    /// Plays ticks until the monsters are level with the clock.
    pub fn catch_up(&mut self, run: Pubkey) {
        let state: Run = self.read(Ephemeral, &run);
        while self.monsters(run).ticks < state.ticks_at(self.slot()) {
            self.ticks(run, 1);
        }
    }

    pub fn monsters(&self, run: Pubkey) -> Monsters {
        self.read(Ephemeral, &monsters_address(&run))
    }

    pub fn player(&self, run: Pubkey, who: &Keypair) -> PlayerState {
        self.read(Ephemeral, &player_address(&run, &who.pubkey()))
    }

    /// The run's player accounts in seat order, as the instructions that
    /// read them expect.
    pub fn players_of(&self, run: Pubkey) -> Vec<AccountMeta> {
        let state: Run = self.read(Ephemeral, &run);
        let taken = state.seats.iter().filter(|w| **w != Pubkey::default());
        taken
            .map(|wallet| AccountMeta::new_readonly(player_address(&run, wallet), false))
            .collect()
    }

    pub fn wait_seconds(&mut self, seconds: i64) {
        let mut clock: Clock = self.svm.base().get_sysvar();
        clock.unix_timestamp += seconds;
        self.svm.set_sysvar(&clock);
    }

    pub fn slot(&self) -> u64 {
        self.svm.ephemeral().get_sysvar::<Clock>().slot
    }

    pub fn wait_slots(&mut self, slots: u64) {
        self.svm.warp_to_slot(self.slot() + slots);
    }

    pub fn read<T: AccountDeserialize>(&self, target: TransactionTarget, address: &Pubkey) -> T {
        let account = self
            .svm
            .get_account_for(target, address)
            .expect("account exists");
        T::try_deserialize(&mut account.data.as_slice()).unwrap()
    }

    pub fn balance(&self, address: &Pubkey) -> u64 {
        self.svm
            .get_account_for(Base, address)
            .map_or(0, |a| a.lamports)
    }
}

pub fn instruction(accounts: impl ToAccountMetas, data: impl InstructionData) -> Instruction {
    Instruction::new_with_bytes(
        pawnbound::id(),
        &data.data(),
        accounts.to_account_metas(None),
    )
}

pub fn run_address(creator: &Pubkey, run_id: u64) -> Pubkey {
    Pubkey::find_program_address(
        &[pawnbound::RUN_SEED, creator.as_ref(), &run_id.to_le_bytes()],
        &pawnbound::id(),
    )
    .0
}

pub fn monsters_address(run: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[pawnbound::MONSTERS_SEED, run.as_ref()], &pawnbound::id()).0
}

pub fn player_address(run: &Pubkey, wallet: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[pawnbound::PLAYER_SEED, run.as_ref(), wallet.as_ref()],
        &pawnbound::id(),
    )
    .0
}

/// The buffer, record and metadata accounts for handing `account` over.
fn handover(account: &Pubkey) -> [Pubkey; 3] {
    [
        (DELEGATE_BUFFER_TAG, pawnbound::id()),
        (DELEGATION_RECORD_TAG, DELEGATION_PROGRAM_ID),
        (DELEGATION_METADATA_TAG, DELEGATION_PROGRAM_ID),
    ]
    .map(|(tag, program)| Pubkey::find_program_address(&[tag, account.as_ref()], &program).0)
}

#[track_caller]
pub fn fails_with(result: Result<(), String>, name: &str) {
    let logs = result.expect_err("should have failed");
    assert!(logs.contains(name), "expected {name}, got:\n{logs}");
}
