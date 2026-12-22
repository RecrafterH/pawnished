//! A small world for the tests: Solana and the rollup in one process, with a
//! clock we control. `team` pays every fee, as on devnet: players own no SOL.
//! The bank is open, and the vault and the faucet are stocked.

#![allow(dead_code, unused_imports)]

use {
    anchor_lang::{
        prelude::Clock,
        prelude::SlotHashes,
        solana_program::{
            bpf_loader_upgradeable, instruction::Instruction, system_program, sysvar::SysvarId,
        },
        AccountSerialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::{associated_token, token, token_2022},
    ephemeral_rollups_sdk::{
        access_control::structs::EphemeralPermission,
        consts::{
            MAGIC_ACCOUNT_VAULT_ID, MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID, PERMISSION_PROGRAM_ID,
        },
        cpi::DELEGATION_PROGRAM_ID,
        pda::{DELEGATE_BUFFER_TAG, DELEGATION_METADATA_TAG, DELEGATION_RECORD_TAG},
        vrf::consts::VRF_PROGRAM_ID,
    },
    magicsvm::MagicSVM,
    pawnished::{
        accounts, instruction as ix, monsters::IMPS, oracle, CALM_TICKS, CONTRACT_SEED, MAX_SEATS,
        PINCHBAT_SIGHT,
    },
    solana_account::Account,
    solana_message::{Message, VersionedMessage},
    solana_transaction::versioned::VersionedTransaction,
    std::collections::{HashMap, VecDeque},
};

pub use {
    anchor_lang::{
        prelude::{AccountMeta, Pubkey},
        AccountDeserialize,
    },
    magicsvm::TransactionTarget::{self, Base, Ephemeral},
    pawnished::{
        gear::ticket_mint, map::Map, Bag, Contract, Direction, Dungeon, Errand, Gear, Good, Hero,
        Job, Monsters, Phase, PlayerState, Potion, Profile, Record, Region, RoomSize, Run, Stub,
        Ware,
    },
    solana_keypair::Keypair,
    solana_signer::Signer,
};

/// The health of the two heroes the tests play: the host is Garrick and
/// whoever joins is Wren.
pub const HOST_HEALTH: u16 = Hero::Garrick.health();
pub const GUEST_HEALTH: u16 = Hero::Wren.health();

pub const PURSE: u64 = 25 * pawnished::HELLER;

/// What a wallet holds when it first sits down, enough for any purse.
pub const POCKET: u64 = 100 * pawnished::HELLER;
pub const VAULT: u64 = 10_000 * pawnished::HELLER;
pub const FAUCET: u64 = 1_000 * pawnished::HELLER;

pub struct World {
    pub svm: MagicSVM,
    pub team: Keypair,
    pub mint: Pubkey,
    /// Compute units of the last transaction that went through.
    pub last_cost: u64,
    /// The pawn tickets the next host shows at the door, by their mints, to
    /// wear what they are for.
    pub shown: Vec<Pubkey>,
    /// The dungeon the next host opens a room in.
    pub dungeon: Dungeon,
    /// Whether a run stays on the map the oracle drew. The tests know the
    /// first map of each size by heart, so most are moved there.
    pub as_drawn: bool,
}

impl World {
    pub fn new() -> Self {
        let mut world = World::bare();
        world.open_bank(world.mint).unwrap();
        world.fund(&vault_address(), VAULT);
        world.fund(&faucet_address(), FAUCET);
        world
    }

    /// The world before the bank is open: the program, the team that may
    /// upgrade it, and a HELLER mint nobody can mint from.
    pub fn bare() -> Self {
        let mut svm = MagicSVM::new();
        svm.add_program_from_file(pawnished::id(), "../../target/localnet/pawnished.so")
            .expect("build first, see Anchor.toml");
        // The house the local build lets pay for the faucet: the same key every time.
        let team = Keypair::new_from_array([7; 32]);
        svm.airdrop(&team.pubkey(), 10_000_000_000).unwrap();
        svm.warp_to_slot(1_000);
        let mut world = World {
            svm,
            team,
            mint: Pubkey::new_unique(),
            last_cost: 0,
            shown: vec![],
            dungeon: Dungeon::OldMint,
            as_drawn: false,
        };
        world.set_upgrade_authority(Some(world.team.pubkey()));
        world.put_mint(world.mint, pawnished::HELLER_DECIMALS, None);
        world
    }

    /// Says who may upgrade the program, as the loader keeps it on Solana.
    pub fn set_upgrade_authority(&mut self, authority: Option<Pubkey>) {
        let address = program_data_address();
        let mut account = self.svm.get_account_for(Base, &address).unwrap();
        // After the account's kind and the slot of the last deploy.
        account.data[12] = authority.is_some() as u8;
        account.data[13..45].copy_from_slice(authority.unwrap_or_default().as_ref());
        self.svm.set_account(address, account).unwrap();
    }

    /// A token mint without any supply yet.
    pub fn put_mint(&mut self, mint: Pubkey, decimals: u8, authority: Option<Pubkey>) {
        let mut data = vec![0; 82];
        if let Some(authority) = authority {
            data[..4].copy_from_slice(&1u32.to_le_bytes());
            data[4..36].copy_from_slice(authority.as_ref());
        }
        data[44] = decimals;
        data[45] = 1;
        self.put_token_program_account(mint, data);
    }

    /// An empty token account of a wallet, where the wallet's own one would be.
    pub fn put_heller_account(&mut self, wallet: &Pubkey) -> Pubkey {
        let mut data = vec![0; 165];
        data[..32].copy_from_slice(self.mint.as_ref());
        data[32..64].copy_from_slice(wallet.as_ref());
        data[108] = 1;
        let address = self.heller_address(wallet);
        self.put_token_program_account(address, data);
        address
    }

    fn put_token_program_account(&mut self, address: Pubkey, data: Vec<u8>) {
        let account = Account {
            lamports: 10_000_000,
            data,
            owner: token::ID,
            ..Default::default()
        };
        self.svm.set_account(address, account).unwrap();
    }

    /// Adds HELLER to a token account out of thin air, and to the supply.
    pub fn fund(&mut self, token_account: &Pubkey, amount: u64) {
        for (address, at) in [(*token_account, 64), (self.mint, 36)] {
            let mut account = self.svm.get_account_for(Base, &address).unwrap();
            let held = u64::from_le_bytes(account.data[at..at + 8].try_into().unwrap());
            account.data[at..at + 8].copy_from_slice(&(held + amount).to_le_bytes());
            self.svm.set_account(address, account).unwrap();
        }
    }

    /// The HELLER in a token account; none if the account isn't there.
    pub fn heller(&self, token_account: &Pubkey) -> u64 {
        self.svm
            .get_account_for(Base, token_account)
            .filter(|a| a.owner == token::ID)
            .map_or(0, |a| {
                u64::from_le_bytes(a.data[64..72].try_into().unwrap())
            })
    }

    /// The HELLER a wallet holds.
    pub fn pocket(&self, wallet: &Pubkey) -> u64 {
        self.heller(&self.heller_address(wallet))
    }

    pub fn supply(&self) -> u64 {
        let mint = self.svm.get_account_for(Base, &self.mint).unwrap();
        u64::from_le_bytes(mint.data[36..44].try_into().unwrap())
    }

    pub fn heller_address(&self, wallet: &Pubkey) -> Pubkey {
        associated_token::get_associated_token_address(wallet, &self.mint)
    }

    /// Gives a wallet its pocket money the first time it is seen.
    fn stock(&mut self, wallet: &Pubkey) -> Pubkey {
        let address = self.heller_address(wallet);
        if self.svm.get_account_for(Base, &address).is_none() {
            self.put_heller_account(wallet);
            self.fund(&address, POCKET);
        }
        address
    }

    pub fn open_bank(&mut self, mint: Pubkey) -> Result<(), String> {
        let team = self.team.insecure_clone();
        self.open_bank_as(&team, mint)
    }

    pub fn open_bank_as(&mut self, who: &Keypair, mint: Pubkey) -> Result<(), String> {
        self.send(
            accounts::OpenBank {
                team: who.pubkey(),
                program: pawnished::id(),
                program_data: program_data_address(),
                mint,
                bank: bank_address(),
                vault: vault_address(),
                faucet: faucet_address(),
                token_program: token::ID,
                system_program: system_program::ID,
            },
            ix::OpenBank {},
            who,
        )
    }

    /// The faucet's hand-out. Whoever it is for does not sign.
    pub fn claim(&mut self, who: &Keypair) -> Result<(), String> {
        self.send(
            accounts::ClaimHeller {
                payer: self.team.pubkey(),
                wallet: who.pubkey(),
                bank: bank_address(),
                mint: self.mint,
                faucet: faucet_address(),
                wallet_heller: self.heller_address(&who.pubkey()),
                token_program: token::ID,
                associated_token_program: associated_token::ID,
                system_program: system_program::ID,
            },
            ix::ClaimHeller {},
            &self.team.insecure_clone(),
        )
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

    /// A solo run that has ended, with everything back on Solana.
    pub fn played_out(&mut self, host: &Keypair) -> Pubkey {
        let run = self.play(RoomSize::Solo, &[host.insecure_clone()]);
        self.run_out(run);
        self.settle(run).unwrap();
        self.settle_player(run, &host.pubkey()).unwrap();
        run
    }

    pub fn create(&mut self, host: &Keypair, room: RoomSize, purse: u64) -> Result<Pubkey, String> {
        self.create_with(host, room, purse, host.pubkey())
    }

    /// Opens a lobby and names the key that will play the host's hero.
    pub fn create_with(
        &mut self,
        host: &Keypair,
        room: RoomSize,
        purse: u64,
        session: Pubkey,
    ) -> Result<Pubkey, String> {
        let run = run_address(&host.pubkey(), 1);
        let wallet_heller = self.stock(&host.pubkey());
        let shown = std::mem::take(&mut self.shown);
        let mut create = instruction(
            accounts::CreateRun {
                payer: self.team.pubkey(),
                wallet: host.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &host.pubkey()),
                contract: contract_address(&host.pubkey(), Hero::Garrick),
                record: record_address(&host.pubkey()),
                bank: bank_address(),
                mint: self.mint,
                escrow: escrow_address(&run),
                wallet_heller,
                bag: bag_address(&host.pubkey()),
                token_program: token::ID,
                system_program: system_program::ID,
            },
            ix::CreateRun {
                run_id: 1,
                room,
                dungeon: self.dungeon,
                region: Region::Europe,
                purse,
                hero: Hero::Garrick,
                session,
            },
        );
        for mint in shown {
            create.accounts.extend(self.showing(&host.pubkey(), &mint));
            create.accounts.extend(self.charges_shown(&mint));
        }
        let team = self.team.insecure_clone();
        self.send_to(Base, create, &[&team, host])?;
        Ok(run)
    }

    pub fn join(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
        self.join_for(run, who, PURSE)
    }

    /// Takes a seat, agreeing to this purse.
    pub fn join_for(&mut self, run: Pubkey, who: &Keypair, purse: u64) -> Result<(), String> {
        self.join_with(run, who, purse, who.pubkey())
    }

    /// Takes a seat and names the key that will play the hero.
    pub fn join_with(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        purse: u64,
        session: Pubkey,
    ) -> Result<(), String> {
        let wallet_heller = self.stock(&who.pubkey());
        self.send(
            accounts::JoinRun {
                payer: self.team.pubkey(),
                wallet: who.pubkey(),
                run,
                player: player_address(&run, &who.pubkey()),
                contract: contract_address(&who.pubkey(), Hero::Wren),
                record: record_address(&who.pubkey()),
                escrow: escrow_address(&run),
                wallet_heller,
                bag: bag_address(&who.pubkey()),
                token_program: token::ID,
                system_program: system_program::ID,
            },
            ix::JoinRun {
                hero: Hero::Wren,
                purse,
                session,
            },
            who,
        )
    }

    /// Someone else sends a wallet's hero out of the lobby.
    pub fn leave_for(&mut self, run: Pubkey, wallet: &Pubkey, by: &Keypair) -> Result<(), String> {
        let leaving = accounts::LeaveLobby {
            leaver: by.pubkey(),
            ..self.leaving(run, wallet, self.team.pubkey())
        };
        self.send(leaving, ix::LeaveLobby {}, by)
    }

    pub fn leave(&mut self, run: Pubkey, who: &Keypair, rent_to: Pubkey) -> Result<(), String> {
        self.send(
            self.leaving(run, &who.pubkey(), rent_to),
            ix::LeaveLobby {},
            who,
        )
    }

    /// The accounts for a wallet leaving the lobby, with all rent to one address.
    pub fn leaving(&self, run: Pubkey, wallet: &Pubkey, rent_to: Pubkey) -> accounts::LeaveLobby {
        accounts::LeaveLobby {
            leaver: *wallet,
            run,
            monsters: monsters_address(&run),
            player: player_address(&run, wallet),
            player_rent: rent_to,
            run_rent: rent_to,
            escrow: escrow_address(&run),
            wallet_heller: self.heller_address(wallet),
            bag: bag_address(wallet),
            token_program: token::ID,
        }
    }

    pub fn start(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
        self.send(self.starting(run, who.pubkey()), ix::StartRun {}, who)
    }

    /// The accounts for closing a lobby, called by a wallet in its own name.
    pub fn starting(&self, run: Pubkey, caller: Pubkey) -> accounts::StartRun {
        let monsters = monsters_address(&run);
        let [buffer_run, delegation_record_run, delegation_metadata_run] = handover(&run);
        let [buffer_monsters, delegation_record_monsters, delegation_metadata_monsters] =
            handover(&monsters);
        accounts::StartRun {
            payer: self.team.pubkey(),
            caller,
            player: None,
            buffer_run,
            delegation_record_run,
            delegation_metadata_run,
            run,
            buffer_monsters,
            delegation_record_monsters,
            delegation_metadata_monsters,
            monsters,
            bank: bank_address(),
            vault: vault_address(),
            escrow: escrow_address(&run),
            token_program: token::ID,
            owner_program: pawnished::id(),
            delegation_program: DELEGATION_PROGRAM_ID,
            system_program: system_program::ID,
        }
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
                owner_program: pawnished::id(),
                delegation_program: DELEGATION_PROGRAM_ID,
                system_program: system_program::ID,
            },
            ix::DelegatePlayer {},
            &team,
        )
    }

    /// Asks the oracle to begin a run. Sent by a stranger without any SOL:
    /// the rollup charges no fees.
    pub fn ready_run(&mut self, run: Pubkey, players: &[Pubkey]) -> Result<(), String> {
        let stranger = Keypair::new();
        let accounts = readying(run, monsters_address(&run), stranger.pubkey());
        let mut ready = instruction(accounts, ix::ReadyRun {});
        ready
            .accounts
            .extend(players.iter().map(|p| AccountMeta::new(*p, false)));
        self.send_to(Ephemeral, ready, &[&stranger])
    }

    /// Asks the oracle for the next mark of the tide, as a stranger.
    pub fn ask_tide(&mut self, run: Pubkey) -> Result<(), String> {
        let stranger = Keypair::new();
        let ask = instruction(
            accounts::AskTide {
                payer: stranger.pubkey(),
                run,
                monsters: monsters_address(&run),
                oracle_queue: oracle::QUEUE,
                program_identity: oracle::IDENTITY,
                vrf_program: VRF_PROGRAM_ID,
                slot_hashes: SlotHashes::id(),
                system_program: system_program::ID,
            },
            ix::AskTide {},
        );
        self.send_to(Ephemeral, ask, &[&stranger])
    }

    /// Gives the oracle the slot it takes to answer what it was asked.
    pub fn answer(&mut self) {
        for answer in self.svm.warp_to_slot(self.slot() + 1) {
            if let Err(failed) = answer {
                panic!("{:?}\n{}", failed.err, failed.meta.logs.join("\n"));
            }
        }
    }

    /// Begins a run: the oracle is asked, and answers.
    pub fn begin(&mut self, run: Pubkey, players: &[Pubkey]) -> Result<(), String> {
        self.ready_run(run, players)?;
        self.answer();
        if !self.as_drawn {
            self.move_to_first_map(run, players);
        }
        Ok(())
    }

    /// Moves a run that has just begun to the first map of its size, with
    /// its heroes at their spawns and a pack placed anew.
    fn move_to_first_map(&mut self, run: Pubkey, players: &[Pubkey]) {
        let mut state: Run = self.read(Ephemeral, &run);
        if state.layout == 0 {
            return;
        }
        state.layout = 0;
        let mut account = self.svm.ephemeral().get_account(&run).unwrap();
        state
            .try_serialize(&mut account.data.as_mut_slice())
            .unwrap();
        self.svm.ephemeral_mut().set_account(run, account).unwrap();
        self.set_monsters(run, |monsters| {
            let mut dice = monsters.dice;
            monsters.find = Gear::None;
            monsters.place(&state, &mut dice);
        });
        let map = Map::of(&state);
        for address in players {
            let mut player: PlayerState = self.read(Ephemeral, address);
            (player.x, player.y) = map.spawn(player.seat as usize);
            let mut account = self.svm.ephemeral().get_account(address).unwrap();
            player
                .try_serialize(&mut account.data.as_mut_slice())
                .unwrap();
            self.svm
                .ephemeral_mut()
                .set_account(*address, account)
                .unwrap();
        }
    }

    /// Moves the slimes of a run to where the tests expect them, in this
    /// order, and has them stay there until a hero comes by. The oracle put
    /// them somewhere else, and left to themselves they would wander. The
    /// chests go to the first places the map has for them, the Mintmaster
    /// sleeps until a test wakes him, and no bot sits in an empty seat.
    pub fn line_up(&mut self, run: Pubkey) {
        let state: Run = self.read(Ephemeral, &run);
        let lairs: &[(u8, u8)] = match state.room {
            RoomSize::Solo | RoomSize::Duel => &[
                (9, 4),
                (7, 6),
                (21, 21),
                (24, 24),
                (2, 27),
                (29, 7),
                (2, 10),
                (24, 13),
                (13, 27),
                (27, 27),
            ],
            RoomSize::Squad => &[
                (39, 2),
                (5, 4),
                (36, 5),
                (3, 6),
                (13, 9),
                (37, 10),
                (27, 13),
                (18, 27),
                (29, 27),
                (5, 37),
                (2, 40),
                (33, 40),
                (39, 40),
                (20, 2),
                (28, 2),
                (45, 7),
                (5, 41),
                (10, 42),
                (45, 23),
                (42, 42),
                (20, 45),
                (44, 34),
            ],
            RoomSize::Full => &first_map(RoomSize::Full).lairs()[..30],
        };
        assert_eq!(lairs.len(), first_map(state.room).slimes());
        self.set_monsters(run, |monsters| {
            for (slime, &(x, y)) in monsters.list.iter_mut().zip(lairs) {
                assert!(first_map(state.room).lairs().contains(&(x, y)));
                (slime.x, slime.y) = (x, y);
                slime.home = None;
            }
            let map = first_map(state.room);
            let spots = &map.chest_spots()[..map.chests()];
            for (chest, &(x, y)) in monsters.chests.iter_mut().zip(spots) {
                (chest.x, chest.y) = (x, y);
            }
            monsters.master_at = 0;
            // The bots of the empty seats are gone as well.
            for bot in &mut monsters.list[IMPS..IMPS + MAX_SEATS] {
                bot.health = 0;
            }
        });
    }

    /// Rewrites the monsters of a run, over what is there: the account
    /// keeps its room for what comes later.
    pub fn set_monsters(&mut self, run: Pubkey, change: impl FnOnce(&mut Monsters)) {
        let mut monsters = self.monsters(run);
        change(&mut monsters);
        let address = monsters_address(&run);
        let mut account = self.svm.ephemeral().get_account(&address).unwrap();
        monsters
            .try_serialize(&mut account.data.as_mut_slice())
            .unwrap();
        self.svm
            .ephemeral_mut()
            .set_account(address, account)
            .unwrap();
    }

    /// Rewrites a hero the same way.
    pub fn set_player(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        change: impl FnOnce(&mut PlayerState),
    ) {
        let mut player = self.player(run, who);
        change(&mut player);
        let address = player_address(&run, &who.pubkey());
        let mut account = self.svm.ephemeral().get_account(&address).unwrap();
        player
            .try_serialize(&mut account.data.as_mut_slice())
            .unwrap();
        self.svm
            .ephemeral_mut()
            .set_account(address, account)
            .unwrap();
    }

    /// A run that is being played, with one human per keypair and the
    /// slimes where `line_up` puts them.
    pub fn play(&mut self, room: RoomSize, humans: &[Keypair]) -> Pubkey {
        let run = self.play_as_drawn(room, humans);
        self.line_up(run);
        run
    }

    /// A run that is being played, just as the oracle began it.
    pub fn play_as_drawn(&mut self, room: RoomSize, humans: &[Keypair]) -> Pubkey {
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
                session: who.pubkey(),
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
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::Attack { direction, number },
        );
        attack.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, attack, &[who])
    }

    pub fn use_ability(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        direction: Direction,
        number: u32,
    ) -> Result<(), String> {
        let mut ability = instruction(
            accounts::UseAbility {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::UseAbility { direction, number },
        );
        ability.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, ability, &[who])
    }

    pub fn open_chest(&mut self, run: Pubkey, who: &Keypair, number: u32) -> Result<(), String> {
        let mut open = instruction(
            accounts::OpenChest {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::OpenChest { number },
        );
        open.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, open, &[who])
    }

    pub fn loot_chest(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
        let mut loot = instruction(
            accounts::OpenChest {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::LootChest {},
        );
        loot.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, loot, &[who])
    }

    pub fn brew(&mut self, run: Pubkey, who: &Keypair, potion: Potion) -> Result<(), String> {
        let mut brew = instruction(
            accounts::BrewPotion {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::BrewPotion { potion },
        );
        brew.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, brew, &[who])
    }

    pub fn buy(&mut self, run: Pubkey, who: &Keypair, ware: Ware) -> Result<(), String> {
        let buy = instruction(
            accounts::BuyWare {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::BuyWare { ware },
        );
        self.send_to(Ephemeral, buy, &[who])
    }

    pub fn use_ware(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        ware: Ware,
        direction: Direction,
        number: u32,
    ) -> Result<(), String> {
        let mut uses = instruction(
            accounts::UseWare {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::UseWare {
                ware,
                direction,
                number,
            },
        );
        uses.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, uses, &[who])
    }

    /// Sent by a stranger, like `begin`.
    pub fn borrow(&mut self, run: Pubkey, who: &Keypair, amount: u64) -> Result<(), String> {
        let borrow = instruction(
            accounts::Borrow {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::Borrow { amount },
        );
        self.send_to(Ephemeral, borrow, &[who])
    }

    /// Sells the dust a hero carries.
    pub fn sell(&mut self, run: Pubkey, who: &Keypair, min_heller: u64) -> Result<(), String> {
        self.sell_good(run, who, Good::Dust, min_heller)
    }

    pub fn sell_good(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        good: Good,
        min_heller: u64,
    ) -> Result<(), String> {
        let sell = instruction(
            accounts::SellLoot {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::SellLoot { good, min_heller },
        );
        self.send_to(Ephemeral, sell, &[who])
    }

    pub fn throw(&mut self, run: Pubkey, who: &Keypair) -> Result<(), String> {
        let throw = instruction(
            accounts::ThrowCoins {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::ThrowCoins {},
        );
        self.send_to(Ephemeral, throw, &[who])
    }

    pub fn place_bounty(&mut self, run: Pubkey, who: &Keypair, on: &Keypair) -> Result<(), String> {
        let place = instruction(
            accounts::PlaceBounty {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
                rival: player_address(&run, &on.pubkey()),
            },
            ix::PlaceBounty {},
        );
        self.send_to(Ephemeral, place, &[who])
    }

    pub fn leave_run(&mut self, run: Pubkey, who: &Keypair, min_home: u64) -> Result<(), String> {
        let leave = instruction(
            accounts::LeaveRun {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::LeaveRun { min_home },
        );
        self.send_to(Ephemeral, leave, &[who])
    }

    /// Puts a hero on a tile, however far away it is.
    pub fn place(&mut self, run: Pubkey, who: &Keypair, (x, y): (u8, u8)) {
        let address = player_address(&run, &who.pubkey());
        let mut account = self.svm.ephemeral().get_account(&address).unwrap();
        // After the mark, three keys, the seat and the hero.
        account.data[138..140].copy_from_slice(&[x, y]);
        self.svm
            .ephemeral_mut()
            .set_account(address, account)
            .unwrap();
        assert_eq!(position(self, run, who), (x, y));
    }

    /// Marks a hero as gone through the gate, wherever they stand.
    /// The toll a hero pays at the gate: the room's toll at the moment they
    /// leave, or left, and no more than they made below once the
    /// Tollkeeper has bought what is in their pouch.
    pub fn toll_due(&self, run: Pubkey, who: &Keypair) -> u64 {
        let (state, monsters, mut player) =
            (self.run(run), self.monsters(run), self.player(run, who));
        if player.left_at_slot != 0 {
            return state.toll_of(&player, &monsters, player.left_at_slot);
        }
        player.heller += state.gate_sale(&player.loot, &monsters, self.slot());
        state.toll_of(&player, &monsters, self.slot())
    }

    pub fn spirit_away(&mut self, run: Pubkey, who: &Keypair) {
        let slot = self.slot();
        self.set_player(run, who, |player| player.left_at_slot = slot);
    }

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
            let began = state.began_at_slot();
            let done = self.monsters(run).ticks;
            let due = began + (done as u64 + 1) * pawnished::TICK_SLOTS;
            if self.slot() < due {
                self.svm.warp_to_slot(due);
            }
            self.tick(run).unwrap();

            let monsters = self.monsters(run);
            assert!(monsters.ticks > done);
            let map = Map::of(&state);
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

    /// Ends the run on the rollup. Sent by a stranger, like `begin`.
    pub fn settle(&mut self, run: Pubkey) -> Result<(), String> {
        let stranger = Keypair::new();
        let mut settle = instruction(
            accounts::SettleRun {
                payer: stranger.pubkey(),
                run,
                monsters: monsters_address(&run),
                magic_program: MAGIC_PROGRAM_ID,
                magic_context: MAGIC_CONTEXT_ID,
            },
            ix::SettleRun {},
        );
        let state: Run = self.read(Ephemeral, &run);
        if state.phase == Phase::Running {
            settle.accounts.extend(self.players_of(run));
        }
        self.send_to(Ephemeral, settle, &[&stranger])?;
        self.forget_handover(&run);
        self.forget_handover(&monsters_address(&run));
        Ok(())
    }

    pub fn settle_player(&mut self, run: Pubkey, wallet: &Pubkey) -> Result<(), String> {
        let stranger = Keypair::new();
        let settle = instruction(
            accounts::SettlePlayer {
                payer: stranger.pubkey(),
                run,
                player: player_address(&run, wallet),
                magic_program: MAGIC_PROGRAM_ID,
                magic_context: MAGIC_CONTEXT_ID,
            },
            ix::SettlePlayer {},
        );
        self.send_to(Ephemeral, settle, &[&stranger])?;
        self.forget_handover(&player_address(&run, wallet));
        Ok(())
    }

    /// On Solana the delegation program closes an account's record when the
    /// account comes back. The test engine leaves it, and would take the
    /// account for a delegated one again.
    fn forget_handover(&mut self, account: &Pubkey) {
        for address in &handover(account)[1..] {
            self.svm
                .base_mut()
                .set_account(*address, Default::default())
                .unwrap();
        }
    }

    /// Back on Solana, sent by the team: the player signs nothing.
    pub fn close(&mut self, run: Pubkey, wallet: &Pubkey, rent_to: Pubkey) -> Result<(), String> {
        self.close_with(self.closing(run, wallet, rent_to))
    }

    /// The accounts for paying out and closing a player, with all rent to one address.
    pub fn closing(&self, run: Pubkey, wallet: &Pubkey, rent_to: Pubkey) -> accounts::ClosePlayer {
        let player = player_address(&run, wallet);
        // A seat that is gone has no hero any more. Closing it fails on the seat.
        let hero = self
            .svm
            .get_account_for(Base, &player)
            .and_then(|seat| PlayerState::try_deserialize(&mut seat.data.as_slice()).ok())
            .map_or(Hero::Garrick, |seat| seat.hero);
        accounts::ClosePlayer {
            run,
            monsters: monsters_address(&run),
            player,
            contract: contract_address(wallet, hero),
            record: record_address(wallet),
            player_rent: rent_to,
            run_rent: rent_to,
            escrow: escrow_address(&run),
            wallet_heller: self.heller_address(wallet),
            vault: vault_address(),
            bag: bag_address(wallet),
            mint: self.mint,
            token_program: token::ID,
        }
    }

    /// The same, naming the errand the player took.
    pub fn close_on_an_errand(&mut self, run: Pubkey, wallet: &Pubkey) -> Result<(), String> {
        self.close_naming(run, wallet, errand_address(&run, wallet))
    }

    /// Pays a player out, naming this errand as theirs.
    pub fn close_naming(
        &mut self,
        run: Pubkey,
        wallet: &Pubkey,
        errand: Pubkey,
    ) -> Result<(), String> {
        let team = self.team.insecure_clone();
        let mut close = instruction(self.closing(run, wallet, team.pubkey()), ix::ClosePlayer {});
        close.accounts.push(AccountMeta::new(errand, false));
        close
            .accounts
            .push(AccountMeta::new(asked_address(wallet), false));
        self.send_to(Base, close, &[&team])
    }

    /// In the lobby: the team pays for a player's errand, as it paid for their seat.
    pub fn take_errand(&mut self, run: Pubkey, wallet: &Pubkey) -> Result<(), String> {
        let team = self.team.insecure_clone();
        self.take_errand_as(&team, run, wallet)
    }

    pub fn take_errand_as(
        &mut self,
        payer: &Keypair,
        run: Pubkey,
        wallet: &Pubkey,
    ) -> Result<(), String> {
        self.send(
            accounts::TakeErrand {
                payer: payer.pubkey(),
                run,
                player: player_address(&run, wallet),
                errand: errand_address(&run, wallet),
                asked: asked_address(wallet),
                system_program: system_program::ID,
            },
            ix::TakeErrand {},
            payer,
        )
    }

    /// Sends the errand to the rollup.
    pub fn send_errand(&mut self, run: Pubkey, wallet: &Pubkey) -> Result<(), String> {
        let team = self.team.insecure_clone();
        let errand = errand_address(&run, wallet);
        let [buffer_errand, delegation_record_errand, delegation_metadata_errand] =
            handover(&errand);
        self.send(
            accounts::SendErrand {
                payer: team.pubkey(),
                buffer_errand,
                delegation_record_errand,
                delegation_metadata_errand,
                errand,
                owner_program: pawnished::id(),
                delegation_program: DELEGATION_PROGRAM_ID,
                system_program: system_program::ID,
            },
            ix::SendErrand {},
            &team,
        )
    }

    /// Seals it there and asks the oracle for its job, as a stranger.
    pub fn seal_errand(&mut self, run: Pubkey, wallet: &Pubkey) -> Result<(), String> {
        let stranger = Keypair::new();
        let errand = errand_address(&run, wallet);
        let seal = instruction(
            accounts::SealErrand {
                payer: stranger.pubkey(),
                errand,
                permission: EphemeralPermission::find_pda(&errand).0,
                permission_program: PERMISSION_PROGRAM_ID,
                ephemeral_vault: MAGIC_ACCOUNT_VAULT_ID,
                magic_program: MAGIC_PROGRAM_ID,
                oracle_queue: oracle::QUEUE,
                program_identity: oracle::IDENTITY,
                vrf_program: VRF_PROGRAM_ID,
                slot_hashes: SlotHashes::id(),
                system_program: system_program::ID,
            },
            ix::SealErrand {},
        );
        self.send_to(Ephemeral, seal, &[&stranger])
    }

    /// Opens it, which sends it back to Solana.
    pub fn open_errand(
        &mut self,
        run: Pubkey,
        wallet: &Pubkey,
        who: &Keypair,
    ) -> Result<(), String> {
        let errand = errand_address(&run, wallet);
        let open = instruction(
            accounts::OpenErrand {
                payer: who.pubkey(),
                errand,
                permission: EphemeralPermission::find_pda(&errand).0,
                permission_program: PERMISSION_PROGRAM_ID,
                ephemeral_vault: MAGIC_ACCOUNT_VAULT_ID,
                magic_program: MAGIC_PROGRAM_ID,
                magic_context: MAGIC_CONTEXT_ID,
            },
            ix::OpenErrand {},
        );
        self.send_to(Ephemeral, open, &[who])?;
        self.forget_handover(&errand);
        Ok(())
    }

    /// What `reader` is shown of an errand on the rollup: nothing, unless
    /// its permission lets them.
    pub fn errand_shown_to(
        &mut self,
        run: Pubkey,
        wallet: &Pubkey,
        reader: Pubkey,
    ) -> Option<Errand> {
        self.svm.set_authorized_user(Some(reader));
        let shown = self
            .svm
            .get_account_for(Ephemeral, &errand_address(&run, wallet))
            .map(|account| Errand::try_deserialize(&mut account.data.as_slice()).unwrap());
        self.svm.set_authorized_user(None);
        shown
    }

    /// Writes a job into a sealed errand, in place of the one the oracle drew.
    pub fn set_job(&mut self, run: Pubkey, wallet: &Pubkey, job: Job) {
        let address = errand_address(&run, wallet);
        let mut account = self.svm.ephemeral().get_account(&address).unwrap();
        let mut errand = Errand::try_deserialize(&mut account.data.as_slice()).unwrap();
        errand.job = Some(job);
        errand
            .try_serialize(&mut account.data.as_mut_slice())
            .unwrap();
        self.svm
            .ephemeral_mut()
            .set_account(address, account)
            .unwrap();
    }

    /// Pays a player out with these accounts, naming the address of their
    /// errand after them as every payout must, whether they took one or not.
    pub fn close_with(&mut self, accounts: accounts::ClosePlayer) -> Result<(), String> {
        let team = self.team.insecure_clone();
        let errand = self.errand_of(&accounts.player);
        let mut close = instruction(accounts, ix::ClosePlayer {});
        close.accounts.push(AccountMeta::new(errand, false));
        self.send_to(Base, close, &[&team])
    }

    /// Where the errand of the player at this address is, or would be.
    pub fn errand_of(&self, player: &Pubkey) -> Pubkey {
        self.svm
            .get_account_for(Base, player)
            .and_then(|seat| PlayerState::try_deserialize(&mut seat.data.as_slice()).ok())
            .map_or(Pubkey::default(), |seat| {
                errand_address(&seat.run, &seat.wallet)
            })
    }

    /// What a wallet has done over all its runs.
    pub fn record(&self, wallet: &Pubkey) -> Record {
        self.read(Base, &record_address(wallet))
    }

    /// A wallet's contract with the Usurer for one of its debtors.
    pub fn contract(&self, wallet: &Pubkey, hero: Hero) -> Contract {
        self.read(Base, &contract_address(wallet, hero))
    }

    /// Says what a debtor has paid off so far, whatever they really have.
    pub fn set_repaid(&mut self, wallet: &Pubkey, hero: Hero, repaid: u64) {
        let address = contract_address(wallet, hero);
        let mut contract = self.contract(wallet, hero);
        contract.repaid = repaid;
        let mut account = self.svm.get_account_for(Base, &address).unwrap();
        contract
            .try_serialize(&mut account.data.as_mut_slice())
            .unwrap();
        self.svm.set_account(address, account).unwrap();
    }

    /// Buys potions and wares from the Merchant in town.
    pub fn stock_up(
        &mut self,
        who: &Keypair,
        potions: [u8; 3],
        wares: [u8; 4],
    ) -> Result<(), String> {
        let wallet_heller = self.stock(&who.pubkey());
        self.send(
            accounts::StockUp {
                payer: self.team.pubkey(),
                wallet: who.pubkey(),
                bag: bag_address(&who.pubkey()),
                wallet_heller,
                vault: vault_address(),
                token_program: token::ID,
                system_program: system_program::ID,
            },
            ix::StockUp { potions, wares },
            who,
        )
    }

    pub fn bag(&self, wallet: &Pubkey) -> Bag {
        self.read(Base, &bag_address(wallet))
    }

    /// Pays down a debtor's contract out of the wallet.
    pub fn repay(&mut self, who: &Keypair, hero: Hero, amount: u64) -> Result<(), String> {
        self.send(
            accounts::Repay {
                wallet: who.pubkey(),
                contract: contract_address(&who.pubkey(), hero),
                wallet_heller: self.heller_address(&who.pubkey()),
                vault: vault_address(),
                token_program: token::ID,
            },
            ix::Repay { amount },
            who,
        )
    }

    /// What follows an instruction that opens a run for each ticket its
    /// wallet shows: the wallet's token account, the ticket's stub and the
    /// player account of whoever wore it last.
    pub fn showing(&self, wallet: &Pubkey, mint: &Pubkey) -> [AccountMeta; 3] {
        let stub = stub_address(mint);
        let wearer = self.read::<Stub>(Base, &stub).wearer;
        [
            AccountMeta::new_readonly(ticket_address(wallet, mint), false),
            AccountMeta::new(stub, false),
            AccountMeta::new_readonly(wearer, false),
        ]
    }

    /// The fourth account an arm takes: the record of its charges.
    pub fn charges_shown(&self, mint: &Pubkey) -> Option<AccountMeta> {
        let gear = self.read::<Stub>(Base, &stub_address(mint)).gear;
        (gear.charges().1 > 0).then(|| AccountMeta::new(charges_address(mint), false))
    }

    /// What is left in an arm.
    pub fn charges(&self, mint: &Pubkey) -> u16 {
        self.read::<pawnished::Charges>(Base, &charges_address(mint))
            .left
    }

    /// Leaves the lobby with the arm this ticket is for.
    pub fn leave_armed(&mut self, run: Pubkey, who: &Keypair, mint: &Pubkey) -> Result<(), String> {
        let team = self.team.insecure_clone();
        let leaving = self.leaving(run, &who.pubkey(), team.pubkey());
        let mut leave = instruction(leaving, ix::LeaveLobby {});
        leave.accounts.extend([
            AccountMeta::new_readonly(stub_address(mint), false),
            AccountMeta::new(charges_address(mint), false),
        ]);
        self.send_to(Base, leave, &[&team, who])
    }

    /// Pays a player out and names the arm they came with after the rest.
    pub fn close_armed(
        &mut self,
        run: Pubkey,
        wallet: &Pubkey,
        mint: &Pubkey,
    ) -> Result<(), String> {
        let team = self.team.insecure_clone();
        let mut close = instruction(self.closing(run, wallet, team.pubkey()), ix::ClosePlayer {});
        close.accounts.extend([
            AccountMeta::new(errand_address(&run, wallet), false),
            AccountMeta::new_readonly(stub_address(mint), false),
            AccountMeta::new(charges_address(mint), false),
        ]);
        self.send_to(Base, close, &[&team])
    }

    /// Looses a bolt or thrusts a pike.
    pub fn use_arm(
        &mut self,
        run: Pubkey,
        who: &Keypair,
        direction: Direction,
        number: u32,
    ) -> Result<(), String> {
        let mut uses = instruction(
            accounts::UseArm {
                session: who.pubkey(),
                run,
                monsters: monsters_address(&run),
                player: player_address(&run, &who.pubkey()),
            },
            ix::UseArm { direction, number },
        );
        uses.accounts.extend(self.players_of(run));
        self.send_to(Ephemeral, uses, &[who])
    }

    /// Offers a wallet's pawn ticket on the Pawn Exchange.
    pub fn list(&mut self, seller: &Keypair, mint: &Pubkey, price: u64) -> Result<(), String> {
        self.send(
            accounts::ListTicket {
                payer: self.team.pubkey(),
                seller: seller.pubkey(),
                mint: *mint,
                ticket: ticket_address(&seller.pubkey(), mint),
                stub: stub_address(mint),
                charges: charges_address(mint),
                listing: listing_address(mint, &seller.pubkey()),
                exchange: exchange_address(),
                token_program: token_2022::ID,
                system_program: system_program::ID,
            },
            ix::ListTicket { price },
            seller,
        )
    }

    pub fn cancel(&mut self, seller: &Keypair, mint: &Pubkey) -> Result<(), String> {
        self.send(
            accounts::CancelListing {
                seller: seller.pubkey(),
                payer: self.team.pubkey(),
                listing: listing_address(mint, &seller.pubkey()),
                ticket: Some(ticket_address(&seller.pubkey(), mint)),
                token_program: token_2022::ID,
            },
            ix::CancelListing {},
            seller,
        )
    }

    /// Buys what a seller has listed, at the price the buyer saw and with
    /// what is left in it right now.
    pub fn buy_ticket(
        &mut self,
        buyer: &Keypair,
        seller: &Pubkey,
        mint: &Pubkey,
        price: u64,
    ) -> Result<(), String> {
        let left = self.charges(mint);
        self.buy_ticket_seen(buyer, seller, mint, price, left)
    }

    /// Buys a listed ticket that the buyer saw with `left` in it.
    pub fn buy_ticket_seen(
        &mut self,
        buyer: &Keypair,
        seller: &Pubkey,
        mint: &Pubkey,
        price: u64,
        left: u16,
    ) -> Result<(), String> {
        let buyer_heller = self.stock(&buyer.pubkey());
        self.send(
            accounts::BuyTicket {
                payer: self.team.pubkey(),
                buyer: buyer.pubkey(),
                seller: *seller,
                listed_by: self.team.pubkey(),
                listing: listing_address(mint, seller),
                mint: *mint,
                stub: stub_address(mint),
                wearer: self.read::<Stub>(Base, &stub_address(mint)).wearer,
                charges: charges_address(mint),
                ticket: ticket_address(seller, mint),
                bought: ticket_address(&buyer.pubkey(), mint),
                bank: bank_address(),
                heller: self.mint,
                buyer_heller,
                seller_heller: self.heller_address(seller),
                exchange: exchange_address(),
                token_program: token::ID,
                ticket_program: token_2022::ID,
                associated_token_program: associated_token::ID,
                system_program: system_program::ID,
            },
            ix::BuyTicket { price, left },
            buyer,
        )
    }

    /// Takes a name for a wallet. Whoever had one gives it up with it.
    pub fn set_name(&mut self, wallet: &Keypair, name: &str) -> Result<(), String> {
        let profile = profile_address(&wallet.pubkey());
        let had = self
            .svm
            .get_account_for(Base, &profile)
            .filter(|account| !account.data.is_empty())
            .map(|_| self.read::<Profile>(Base, &profile).name);
        self.set_name_giving_up(wallet, name, had.as_deref())
    }

    pub fn set_name_giving_up(
        &mut self,
        wallet: &Keypair,
        name: &str,
        given_up: Option<&str>,
    ) -> Result<(), String> {
        self.send(
            accounts::SetName {
                payer: self.team.pubkey(),
                wallet: wallet.pubkey(),
                profile: profile_address(&wallet.pubkey()),
                claim: name_address(name),
                given_up: given_up.map(name_address),
                refund: given_up.map(|_| self.team.pubkey()),
                system_program: system_program::ID,
            },
            ix::SetName { name: name.into() },
            wallet,
        )
    }

    /// Moves a guest's HELLER to another wallet.
    pub fn carry_heller(&mut self, guest: &Keypair, wallet: &Pubkey) -> Result<(), String> {
        let guest_heller = self.stock(&guest.pubkey());
        self.send(
            accounts::CarryHeller {
                payer: self.team.pubkey(),
                guest: guest.pubkey(),
                wallet: *wallet,
                bank: bank_address(),
                mint: self.mint,
                guest_heller,
                wallet_heller: self.heller_address(wallet),
                token_program: token::ID,
                associated_token_program: associated_token::ID,
                system_program: system_program::ID,
            },
            ix::CarryHeller {},
            guest,
        )
    }

    /// And one of their pawn tickets.
    pub fn carry_ticket(
        &mut self,
        guest: &Keypair,
        wallet: &Pubkey,
        mint: &Pubkey,
    ) -> Result<(), String> {
        self.send(
            accounts::CarryTicket {
                payer: self.team.pubkey(),
                guest: guest.pubkey(),
                wallet: *wallet,
                mint: *mint,
                stub: stub_address(mint),
                wearer: self.read::<Stub>(Base, &stub_address(mint)).wearer,
                ticket: ticket_address(&guest.pubkey(), mint),
                carried: ticket_address(wallet, mint),
                ticket_program: token_2022::ID,
                associated_token_program: associated_token::ID,
                system_program: system_program::ID,
            },
            ix::CarryTicket {},
            guest,
        )
    }

    /// And what they paid down on one debtor's contract.
    pub fn carry_debtor(
        &mut self,
        guest: &Keypair,
        wallet: &Pubkey,
        hero: Hero,
    ) -> Result<(), String> {
        self.send(
            accounts::CarryDebtor {
                payer: self.team.pubkey(),
                guest: guest.pubkey(),
                wallet: *wallet,
                guest_contract: contract_address(&guest.pubkey(), hero),
                contract: contract_address(wallet, hero),
                system_program: system_program::ID,
            },
            ix::CarryDebtor { hero },
            guest,
        )
    }

    /// And what they bought in town and have not used.
    pub fn carry_bag(&mut self, guest: &Keypair, wallet: &Pubkey) -> Result<(), String> {
        self.send(
            accounts::CarryBag {
                payer: self.team.pubkey(),
                guest: guest.pubkey(),
                wallet: *wallet,
                guest_bag: bag_address(&guest.pubkey()),
                bag: bag_address(wallet),
                system_program: system_program::ID,
            },
            ix::CarryBag {},
            guest,
        )
    }

    /// Takes a listing down without naming the ticket's account.
    pub fn cancel_without_ticket(&mut self, seller: &Keypair, mint: &Pubkey) -> Result<(), String> {
        self.send(
            accounts::CancelListing {
                seller: seller.pubkey(),
                payer: self.team.pubkey(),
                listing: listing_address(mint, &seller.pubkey()),
                ticket: None,
                token_program: token_2022::ID,
            },
            ix::CancelListing {},
            seller,
        )
    }

    /// Sells an arm with nothing left in it to the Merchant.
    pub fn scrap(&mut self, wallet: &Keypair, mint: &Pubkey) -> Result<(), String> {
        self.send(
            accounts::ScrapTicket {
                wallet: wallet.pubkey(),
                mint: *mint,
                ticket: ticket_address(&wallet.pubkey(), mint),
                stub: stub_address(mint),
                wearer: self.read::<Stub>(Base, &stub_address(mint)).wearer,
                charges: charges_address(mint),
                bank: bank_address(),
                vault: vault_address(),
                wallet_heller: self.heller_address(&wallet.pubkey()),
                token_program: token::ID,
                ticket_program: token_2022::ID,
            },
            ix::ScrapTicket {},
            wallet,
        )
    }

    /// Hands a wallet's pawn ticket to another wallet, as a sale would.
    pub fn hand_over(&mut self, mint: &Pubkey, from: &Pubkey, to: &Pubkey) {
        let mut account = self
            .svm
            .get_account_for(Base, &ticket_address(from, mint))
            .unwrap();
        // A token account names its owner after its mint.
        account.data[32..64].copy_from_slice(to.as_ref());
        self.svm
            .set_account(ticket_address(to, mint), account)
            .unwrap();
        self.svm
            .set_account(ticket_address(from, mint), Default::default())
            .unwrap();
    }

    /// The accounts for writing out the pawn ticket that waits on the host's contract.
    pub fn ticket_for(&self, wallet: &Pubkey) -> accounts::MintTicket {
        let waits = self.contract(wallet, Hero::Garrick);
        let (mint, _) = ticket_mint(waits.ticket_gear, &waits.ticket_run, wallet);
        accounts::MintTicket {
            payer: self.team.pubkey(),
            contract: contract_address(wallet, Hero::Garrick),
            wallet: *wallet,
            bank: bank_address(),
            mint,
            ticket: ticket_address(wallet, &mint),
            stub: stub_address(&mint),
            charges: charges_address(&mint),
            token_program: token_2022::ID,
            associated_token_program: associated_token::ID,
            system_program: system_program::ID,
        }
    }

    /// Back on Solana, sent and paid for by the team. Returns the ticket's mint.
    pub fn mint_ticket(&mut self, wallet: &Pubkey) -> Result<Pubkey, String> {
        let accounts = self.ticket_for(wallet);
        let mint = accounts.mint;
        self.mint_ticket_with(accounts)?;
        Ok(mint)
    }

    pub fn mint_ticket_with(&mut self, accounts: accounts::MintTicket) -> Result<(), String> {
        let team = self.team.insecure_clone();
        self.send_to(Base, instruction(accounts, ix::MintTicket {}), &[&team])
    }

    /// Brings an ended run back to Solana and pays everyone out.
    pub fn bring_home(&mut self, run: Pubkey, wallets: &[Pubkey]) {
        let team = self.team.pubkey();
        self.settle(run).unwrap();
        for wallet in wallets {
            self.settle_player(run, wallet).unwrap();
            self.close(run, wallet, team).unwrap();
        }
    }

    /// Waits until time is up and plays the ticks that are left.
    pub fn run_out(&mut self, run: Pubkey) {
        let state: Run = self.read(Ephemeral, &run);
        self.svm.warp_to_slot(state.ends_at_slot);
        while self.monsters(run).ticks < state.ticks_at(self.slot()) {
            self.tick(run).unwrap();
        }
    }

    pub fn monsters(&self, run: Pubkey) -> Monsters {
        self.read(Ephemeral, &monsters_address(&run))
    }

    pub fn run(&self, run: Pubkey) -> Run {
        self.read(Ephemeral, &run)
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

    /// The same on the rollup, which has a clock of its own.
    pub fn wait_seconds_on_the_rollup(&mut self, seconds: i64) {
        let mut clock: Clock = self.svm.ephemeral().get_sysvar();
        clock.unix_timestamp += seconds;
        self.svm.ephemeral_mut().set_sysvar(&clock);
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

/// A wallet that found this in a run, carried it out and has its pawn
/// ticket. Returns the ticket's mint, which it shows at the door to wear it.
pub fn found(w: &mut World, host: &Keypair, gear: Gear) -> Pubkey {
    let run = w.play(RoomSize::Solo, &[host.insecure_clone()]);
    w.set_player(run, host, |player| player.find = gear);
    w.spirit_away(run, host);
    w.run_out(run);
    w.bring_home(run, &[host.pubkey()]);
    w.mint_ticket(&host.pubkey()).unwrap()
}

pub fn humans<const N: usize>() -> [Keypair; N] {
    std::array::from_fn(|_| Keypair::new())
}

/// The slime that waits beside the first spawn of the squad map, on (5, 4).
pub const NEAR: usize = 1;

/// One hero alone on the squad map, with the slimes where `line_up` puts
/// them. They spawn on (8, 4), three steps from `NEAR`; every other slime is
/// too far off to notice them there.
pub fn alone() -> (World, Keypair, Pubkey) {
    let mut w = World::new();
    let host = Keypair::new();
    let run = w.play(RoomSize::Squad, &[host.insecure_clone()]);
    (w, host, run)
}

pub fn position(w: &World, run: Pubkey, who: &Keypair) -> (u8, u8) {
    let p = w.player(run, who);
    (p.x, p.y)
}

pub fn slime(w: &World, run: Pubkey, i: usize) -> (u8, u8) {
    let m = w.monsters(run).list[i];
    (m.x, m.y)
}

/// Waits until the hero may act again and returns the number to send.
pub fn ready(w: &mut World, run: Pubkey, who: &Keypair) -> u32 {
    let p = w.player(run, who);
    if w.slot() < p.next_action_slot {
        w.svm.warp_to_slot(p.next_action_slot);
    }
    p.last_action + 1
}

pub fn step(w: &mut World, run: Pubkey, who: &Keypair, direction: Direction) {
    let number = ready(w, run, who);
    w.step(run, who, direction, number).unwrap();
}

pub fn swing(
    w: &mut World,
    run: Pubkey,
    who: &Keypair,
    direction: Direction,
) -> Result<(), String> {
    let number = ready(w, run, who);
    w.attack(run, who, direction, number)
}

pub fn ability(
    w: &mut World,
    run: Pubkey,
    who: &Keypair,
    direction: Direction,
) -> Result<(), String> {
    let number = ready(w, run, who);
    w.use_ability(run, who, direction, number)
}

/// Walks the shortest way to a tile, around walls, chests and monsters.
pub fn walk_to(w: &mut World, run: Pubkey, who: &Keypair, target: (u8, u8)) {
    let map = first_map(w.read::<Run>(Ephemeral, &run).room);
    let monsters = w.monsters(run);
    let start = position(w, run, who);
    let mut came_by = HashMap::from([(start, None)]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, y)) = queue.pop_front() {
        for direction in [
            Direction::Up,
            Direction::Right,
            Direction::Down,
            Direction::Left,
        ] {
            let next = direction.from(x, y);
            let open =
                !monsters.is_solid(map, next.0, next.1) && monsters.at(next.0, next.1).is_none();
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

/// The hero stands on (8, 3) and the calm is over: the slime has hopped from
/// (5, 4) to (8, 4), a tile every other tick, and is about to wind up.
pub fn slime_at_their_feet() -> (World, Keypair, Pubkey) {
    let (mut w, host, run) = alone();
    walk_to(&mut w, run, &host, (8, 3));
    w.catch_up(run);
    w.ticks(run, CALM_TICKS - w.monsters(run).ticks + 5);
    assert_eq!(slime(&w, run, NEAR), (8, 4));
    (w, host, run)
}

/// The floor in front of the gate on the map the tests are played on.
pub fn gate(room: RoomSize) -> (u8, u8) {
    gate_of(first_map(room))
}

/// The floor in front of a map's gate.
pub fn gate_of(map: &Map) -> (u8, u8) {
    (0..=u8::MAX)
        .flat_map(|y| (0..=u8::MAX).map(move |x| (x, y)))
        .find(|&(x, y)| map.at_gate(x, y))
        .unwrap()
}

/// The floor in front of the Merchant's stall.
pub fn merchant(room: RoomSize) -> (u8, u8) {
    let map = first_map(room);
    let near = |x: u8, y: u8| map.at_merchant(x, y) as usize;
    // The one tile whose four neighbours all count as his, too.
    (1..64)
        .flat_map(|y| (1..64).map(move |x| (x, y)))
        .find(|&(x, y)| {
            near(x, y) + near(x - 1, y) + near(x + 1, y) + near(x, y - 1) + near(x, y + 1) == 5
        })
        .unwrap()
}

/// Keeps every blow, grab and levy off the hero in the first seat. Bots,
/// imps and thieves come right up to the gate, so a test that parks a hero
/// there to watch something else shields them first.
pub fn shield(w: &mut World, run: Pubkey) {
    w.set_monsters(run, |monsters| monsters.guarded_until[0] = u32::MAX);
}

/// Walks to the gate and waits there until this much of the time the gate
/// is open has passed, in percent.
pub fn wait_at_the_gate(w: &mut World, run: Pubkey, who: &Keypair, percent: u64) {
    let state: Run = w.read(Ephemeral, &run);
    walk_to(w, run, who, gate(state.room));
    let opens = state.gate_opens_at_slot();
    w.svm
        .warp_to_slot(opens + (state.time_up_slot() - opens) * percent / 100);
    w.catch_up(run);
}

/// Walks to the nearest tile that no monster can see from where it is now.
pub fn retreat(w: &mut World, run: Pubkey, who: &Keypair) {
    let map = first_map(w.read::<Run>(Ephemeral, &run).room);
    let monsters = w.monsters(run);
    let (x, y) = position(w, run, who);
    let unseen = |&(tx, ty): &(u8, u8)| {
        let alive = monsters.list.iter().filter(|m| m.health > 0);
        !map.is_wall(tx, ty)
            && alive
                .map(|m| m.x.abs_diff(tx) + m.y.abs_diff(ty))
                .all(|gap| gap > PINCHBAT_SIGHT)
    };
    let target = (0..=u8::MAX)
        .flat_map(|ty| (0..=u8::MAX).map(move |tx| (tx, ty)))
        .filter(unseen)
        .min_by_key(|&(tx, ty)| x.abs_diff(tx) as u16 + y.abs_diff(ty) as u16)
        .unwrap();
    walk_to(w, run, who, target);
}

/// Seeks out the nearest slime, again and again, and lets them have their way.
pub fn fall(w: &mut World, run: Pubkey, who: &Keypair) {
    let map = first_map(w.read::<Run>(Ephemeral, &run).room);
    let seat = w.player(run, who).seat;
    while !w.monsters(run).is_dead(seat) {
        let monsters = w.monsters(run);
        let (x, y) = position(w, run, who);
        let gap = |tile: (u8, u8)| x.abs_diff(tile.0) as u16 + y.abs_diff(tile.1) as u16;
        let alive = monsters.list.iter().filter(|m| m.health > 0);
        let nearest = alive.map(|m| (m.x, m.y)).min_by_key(|&m| gap(m)).unwrap();
        if gap(nearest) > 1 {
            let beside = [
                Direction::Up,
                Direction::Right,
                Direction::Down,
                Direction::Left,
            ]
            .map(|d| d.from(nearest.0, nearest.1))
            .into_iter()
            .filter(|&(tx, ty)| !map.is_wall(tx, ty) && monsters.at(tx, ty).is_none())
            .min_by_key(|&tile| gap(tile))
            .unwrap();
            walk_to(w, run, who, beside);
        }
        w.ticks(run, 8);
    }
}

/// Goes after one slime, swinging whenever it is in reach, until it is dead.
pub fn hunt(w: &mut World, run: Pubkey, who: &Keypair, slime: usize) {
    use {std::cmp::Ordering::*, Direction::*};
    for _ in 0..60 {
        let target = w.monsters(run).list[slime];
        if target.health == 0 {
            return;
        }
        let (x, y) = position(w, run, who);
        let toward = match (target.x.cmp(&x), target.y.cmp(&y)) {
            (Less, _) => Left,
            (Greater, _) => Right,
            (_, Less) => Up,
            _ => Down,
        };
        if toward.from(x, y) == (target.x, target.y) {
            swing(w, run, who, toward).unwrap();
        } else {
            let number = ready(w, run, who);
            // A step can fail when the slime has just hopped into the way.
            let _ = w.step(run, who, toward, number);
        }
    }
    panic!("the slime got away");
}

/// The accounts of `ready_run`, for a test to bend.
pub fn readying(run: Pubkey, monsters: Pubkey, payer: Pubkey) -> accounts::ReadyRun {
    accounts::ReadyRun {
        payer,
        run,
        monsters,
        oracle_queue: oracle::QUEUE,
        program_identity: oracle::IDENTITY,
        vrf_program: VRF_PROGRAM_ID,
        slot_hashes: SlotHashes::id(),
        system_program: system_program::ID,
    }
}

pub fn instruction(accounts: impl ToAccountMetas, data: impl InstructionData) -> Instruction {
    Instruction::new_with_bytes(
        pawnished::id(),
        &data.data(),
        accounts.to_account_metas(None),
    )
}

pub fn profile_address(wallet: &Pubkey) -> Pubkey {
    address(&[pawnished::PROFILE_SEED, wallet.as_ref()])
}

/// Where the claim on a name sits, whatever the case it is written in.
pub fn name_address(name: &str) -> Pubkey {
    address(&[pawnished::NAME_SEED, name.to_ascii_lowercase().as_bytes()])
}

pub fn run_address(creator: &Pubkey, run_id: u64) -> Pubkey {
    address(&[pawnished::RUN_SEED, creator.as_ref(), &run_id.to_le_bytes()])
}

fn address(seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, &pawnished::id()).0
}

pub fn bank_address() -> Pubkey {
    address(&[pawnished::BANK_SEED])
}

pub fn vault_address() -> Pubkey {
    address(&[pawnished::VAULT_SEED])
}

pub fn faucet_address() -> Pubkey {
    address(&[pawnished::FAUCET_SEED])
}

/// Every HELLER that a run and its players can have moved: in the players'
/// wallets, the vault, the faucet and the run's escrow while it is open.
/// What was burned has left the supply, so this is the whole of it.
pub fn all_heller(w: &World, run: Pubkey, wallets: &[Pubkey]) -> u64 {
    let escrow = escrow_address(&run);
    let open = w
        .svm
        .get_account_for(Base, &escrow)
        .is_some_and(|account| account.lamports > 0);
    let held: u64 = wallets.iter().map(|wallet| w.pocket(wallet)).sum();
    held + w.heller(&vault_address())
        + w.heller(&faucet_address())
        + if open { w.heller(&escrow) } else { 0 }
}

pub fn escrow_address(run: &Pubkey) -> Pubkey {
    address(&[pawnished::ESCROW_SEED, run.as_ref()])
}

pub fn program_data_address() -> Pubkey {
    Pubkey::find_program_address(&[pawnished::id().as_ref()], &bpf_loader_upgradeable::ID).0
}

pub fn monsters_address(run: &Pubkey) -> Pubkey {
    address(&[pawnished::MONSTERS_SEED, run.as_ref()])
}

/// Where a wallet keeps a pawn ticket.
pub fn ticket_address(wallet: &Pubkey, mint: &Pubkey) -> Pubkey {
    associated_token::get_associated_token_address_with_program_id(wallet, mint, &token_2022::ID)
}

/// The Old Mint's first map for a size of room: the one the tests are played on.
pub fn first_map(room: RoomSize) -> &'static Map {
    &Map::layouts(Dungeon::OldMint, room)[0]
}

pub fn listing_address(mint: &Pubkey, seller: &Pubkey) -> Pubkey {
    address(&[pawnished::LISTING_SEED, mint.as_ref(), seller.as_ref()])
}

pub fn exchange_address() -> Pubkey {
    address(&[pawnished::EXCHANGE_SEED])
}

pub fn charges_address(mint: &Pubkey) -> Pubkey {
    address(&[pawnished::CHARGES_SEED, mint.as_ref()])
}

pub fn stub_address(mint: &Pubkey) -> Pubkey {
    address(&[pawnished::STUB_SEED, mint.as_ref()])
}

pub fn contract_address(wallet: &Pubkey, hero: Hero) -> Pubkey {
    let seeds = [CONTRACT_SEED, wallet.as_ref(), &[hero as u8]];
    Pubkey::find_program_address(&seeds, &pawnished::ID).0
}

pub fn bag_address(wallet: &Pubkey) -> Pubkey {
    address(&[pawnished::BAG_SEED, wallet.as_ref()])
}

pub fn record_address(wallet: &Pubkey) -> Pubkey {
    address(&[pawnished::RECORD_SEED, wallet.as_ref()])
}

pub fn asked_address(wallet: &Pubkey) -> Pubkey {
    address(&[pawnished::ASKED_SEED, wallet.as_ref()])
}

pub fn errand_address(run: &Pubkey, wallet: &Pubkey) -> Pubkey {
    address(&[pawnished::ERRAND_SEED, run.as_ref(), wallet.as_ref()])
}

pub fn player_address(run: &Pubkey, wallet: &Pubkey) -> Pubkey {
    address(&[pawnished::PLAYER_SEED, run.as_ref(), wallet.as_ref()])
}

/// The buffer, record and metadata accounts for handing `account` over.
fn handover(account: &Pubkey) -> [Pubkey; 3] {
    [
        (DELEGATE_BUFFER_TAG, pawnished::id()),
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

/// All a hero carries for the Merchant, of every good, at par.
pub trait Pouch {
    fn pouch(&self) -> u64;
}

impl Pouch for PlayerState {
    fn pouch(&self) -> u64 {
        self.loot.iter().sum()
    }
}
