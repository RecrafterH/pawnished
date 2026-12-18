//! What a wallet's pawn tickets let its hero wear.

use anchor_lang::prelude::*;
use anchor_spl::token_2022::{
    self,
    spl_token_2022::{extension::StateWithExtensions, state::Account as TokenAccount},
};

use crate::{constants::*, error::PawnError, state::*};

/// Where the pawn ticket for a find is minted. The address holds what it is
/// for, the run it was found in and the wallet that found it.
pub fn ticket_mint(gear: Gear, run: &Pubkey, finder: &Pubkey) -> (Pubkey, u8) {
    let seeds = [TICKET_SEED, &[gear as u8], run.as_ref(), finder.as_ref()];
    Pubkey::find_program_address(&seeds, &crate::ID)
}

/// Puts on what a hero wears into a run. Three accounts follow for each
/// ticket the wallet shows: its own token account with the one token of the
/// ticket's mint, the ticket's stub, and the player account the stub names
/// as its last wearer. Whoever bought a ticket wears it like the one who
/// found it, but nobody wears it while that last wearer is still in a run.
pub fn put_on<'info>(
    wallet: &Pubkey,
    player: Pubkey,
    shown: &'info [AccountInfo<'info>],
) -> Result<[Gear; 2]> {
    let (tickets, rest) = shown.as_chunks::<3>();
    require!(rest.is_empty(), PawnError::NotYours);
    let slot = Clock::get()?.slot;
    let mut worn = [Gear::None; 2];
    for [held, stub, last] in tickets {
        require!(*held.owner == token_2022::ID, PawnError::NotYours);
        let mint = {
            let data = held.try_borrow_data()?;
            let token = StateWithExtensions::<TokenAccount>::unpack(&data)
                .map_err(|_| PawnError::NotYours)?
                .base;
            require!(
                token.owner == *wallet && token.amount == 1,
                PawnError::NotYours
            );
            token.mint
        };
        // Only this program writes stubs, and one for every ticket's mint.
        let mut stub = Account::<Stub>::try_from(stub).map_err(|_| PawnError::NotYours)?;
        require!(stub.mint == mint, PawnError::NotYours);
        let place = stub.gear.slot().ok_or(PawnError::NotYours)?;

        require_keys_eq!(last.key(), stub.wearer, PawnError::WornElsewhere);
        let free = stub.wearer == Pubkey::default()
            || stub.wearer == player
            || last.data_is_empty()
            || slot > stub.worn_at_slot + STUB_HOLD_SLOTS;
        require!(free, PawnError::WornElsewhere);
        stub.wearer = player;
        stub.worn_at_slot = slot;
        stub.exit(&crate::ID)?;
        worn[place] = stub.gear;
    }
    Ok(worn)
}
