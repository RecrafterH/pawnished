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

/// What a hero wears into a run: for each ticket the wallet shows, its own
/// token account follows, holding the one token of that ticket's mint.
/// Whoever bought a ticket wears it like the one who found it.
pub fn worn_by(wallet: &Pubkey, shown: &[Worn], held: &[AccountInfo]) -> Result<[Gear; 2]> {
    require!(shown.len() == held.len(), PawnError::NotYours);
    let mut worn = [Gear::None; 2];
    for (ticket, account) in shown.iter().zip(held) {
        let slot = ticket.gear.slot().ok_or(PawnError::NotYours)?;
        let (mint, _) = ticket_mint(ticket.gear, &ticket.run, &ticket.finder);
        require!(*account.owner == token_2022::ID, PawnError::NotYours);
        let data = account.try_borrow_data()?;
        let token = StateWithExtensions::<TokenAccount>::unpack(&data)
            .map_err(|_| PawnError::NotYours)?
            .base;
        let theirs = token.mint == mint && token.owner == *wallet && token.amount == 1;
        require!(theirs, PawnError::NotYours);
        worn[slot] = ticket.gear;
    }
    Ok(worn)
}
