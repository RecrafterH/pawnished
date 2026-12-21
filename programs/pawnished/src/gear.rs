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

/// Where the record of an arm's charges is kept.
pub fn charges_of(mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[CHARGES_SEED, mint.as_ref()], &crate::ID).0
}

/// What is left in an arm, read from the record of its charges. Nothing
/// for what is no arm: only an arm has anything to count. An arm written
/// out before the count was kept has no record, and nothing left in it.
pub fn left_in(gear: Gear, record: &AccountInfo) -> Result<Option<u16>> {
    if gear.charges().0 == 0 {
        return Ok(None);
    }
    if record.owner != &crate::ID {
        return Ok(Some(0));
    }
    let data = record.try_borrow_data()?;
    Ok(Some(Charges::try_deserialize(&mut &data[..])?.left))
}

/// Puts back into an arm what its hero took for a run and never used: its
/// stub and the record of its charges are named for that. Only the arm the
/// hero came with will do.
pub fn give_back<'info>(
    player: &Account<'info, PlayerState>,
    stub: &'info AccountInfo<'info>,
    record: &'info AccountInfo<'info>,
) -> Result<()> {
    let stub = Account::<Stub>::try_from(stub).map_err(|_| PawnError::NotYours)?;
    let (full, a_run) = stub.gear.charges();
    let theirs = stub.wearer == player.key() && stub.gear == player.worn[2] && a_run > 0;
    require!(theirs, PawnError::NotYours);
    require_keys_eq!(record.key(), charges_of(&stub.mint), PawnError::NotYours);
    let mut charges = Account::<Charges>::try_from(record).map_err(|_| PawnError::NotYours)?;
    charges.left = (charges.left + player.arm_left as u16).min(full);
    charges.exit(&crate::ID)
}

/// Puts on what a hero wears into a run, and returns it with the charges
/// their arm has for this run. Three accounts follow for each ticket the
/// wallet shows: its own token account with the one token of the ticket's
/// mint, the ticket's stub, and the player account the stub names as its
/// last wearer. An arm has a fourth, the record of its charges, and what
/// the hero takes into the run comes off that for good. Whoever bought a
/// ticket wears it like the one who found it, but nobody wears it while
/// that last wearer is still in a run, or while it is on offer on the
/// Pawn Exchange: a buyer gets it as it was listed.
pub fn put_on<'info>(
    wallet: &Pubkey,
    player: Pubkey,
    shown: &'info [AccountInfo<'info>],
) -> Result<([Gear; 3], u8)> {
    let slot = Clock::get()?.slot;
    let mut worn = [Gear::None; 3];
    let mut arm_left = 0;
    let mut shown = shown.iter();
    while let Some(held) = shown.next() {
        let stub = shown.next().ok_or(PawnError::NotYours)?;
        let last = shown.next().ok_or(PawnError::NotYours)?;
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
            require!(token.delegate.is_none(), PawnError::OnOffer);
            token.mint
        };
        // Only this program writes stubs, and one for every ticket's mint.
        let mut stub = Account::<Stub>::try_from(stub).map_err(|_| PawnError::NotYours)?;
        require!(stub.mint == mint, PawnError::NotYours);
        let place = stub.gear.slot().ok_or(PawnError::NotYours)?;
        // One ticket to a slot: a second arm would take its charges for nothing.
        require!(worn[place] == Gear::None, PawnError::NotYours);

        require_keys_eq!(last.key(), stub.wearer, PawnError::WornElsewhere);
        let free = stub.wearer == player || stub.is_free(last, slot);
        require!(free, PawnError::WornElsewhere);
        stub.wearer = player;
        stub.worn_at_slot = slot;
        stub.exit(&crate::ID)?;
        worn[place] = stub.gear;

        let (_, a_run) = stub.gear.charges();
        if a_run > 0 {
            let record = shown.next().ok_or(PawnError::NotYours)?;
            require_keys_eq!(record.key(), charges_of(&mint), PawnError::NotYours);
            let mut charges =
                Account::<Charges>::try_from(record).map_err(|_| PawnError::NotYours)?;
            require!(charges.left > 0, PawnError::NoArm);
            arm_left = a_run.min(charges.left.min(u8::MAX as u16) as u8);
            charges.left -= arm_left as u16;
            charges.exit(&crate::ID)?;
        }
    }
    Ok((worn, arm_left))
}
