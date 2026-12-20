//! MagicBlock's oracle draws what nobody may know beforehand: where the
//! slimes wait and where the Merchant's prices head. A draw is asked for in one
//! transaction and answered in another, which only the oracle can sign.

use anchor_lang::{prelude::*, solana_program::instruction::Instruction};
use ephemeral_rollups_sdk::vrf::{
    consts::program_identity_pubkey,
    instructions::{create_request_randomness_ix_const, RequestRandomnessParams},
    types::SerializableAccountMeta,
};

pub use ephemeral_rollups_sdk::vrf::consts::DEFAULT_EPHEMERAL_QUEUE as QUEUE;

/// The address this program asks under. The oracle answers nobody else's
/// requests with a call into this program.
pub const IDENTITY: Pubkey = program_identity_pubkey(&crate::ID);

/// A request for one draw. The answer goes to the instruction with this
/// discriminator, which gets the run, to write to or only to read, its
/// monsters, and whatever else it has to write to.
pub fn request(
    payer: Pubkey,
    answer: &[u8],
    (run, writes_run): (Pubkey, bool),
    monsters: Pubkey,
    more: &[Pubkey],
) -> Instruction {
    let account = |pubkey, is_writable| SerializableAccountMeta {
        pubkey,
        is_signer: false,
        is_writable,
    };
    create_request_randomness_ix_const(
        RequestRandomnessParams {
            payer,
            oracle_queue: QUEUE,
            callback_program_id: crate::ID,
            callback_discriminator: answer.to_vec(),
            accounts_metas: Some(
                [account(run, writes_run), account(monsters, true)]
                    .into_iter()
                    .chain(more.iter().map(|key| account(*key, true)))
                    .collect(),
            ),
            caller_seed: run.to_bytes(),
            callback_args: None,
        },
        IDENTITY,
    )
}

/// A request for one draw about a single account, which the answer writes to.
pub fn request_for(payer: Pubkey, answer: &[u8], account: Pubkey) -> Instruction {
    create_request_randomness_ix_const(
        RequestRandomnessParams {
            payer,
            oracle_queue: QUEUE,
            callback_program_id: crate::ID,
            callback_discriminator: answer.to_vec(),
            accounts_metas: Some(vec![SerializableAccountMeta {
                pubkey: account,
                is_signer: false,
                is_writable: true,
            }]),
            caller_seed: account.to_bytes(),
            callback_args: None,
        },
        IDENTITY,
    )
}
