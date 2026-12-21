use anchor_lang::prelude::*;

#[error_code]
pub enum PawnError {
    #[msg("The purse must be 10, 25 or 50 HELLER")]
    BadPurse,
    #[msg("This run has already started")]
    AlreadyStarted,
    #[msg("Every seat in this room is taken")]
    RoomFull,
    #[msg("Only the host can start before the room is full or the countdown ends")]
    NotReady,
    #[msg("The rent goes back to whoever paid it")]
    WrongRentPayer,
    #[msg("This run is not waiting to begin")]
    NotStarting,
    #[msg("Pass every player of this run, in seat order")]
    WrongPlayers,
    #[msg("This run is not being played right now")]
    NotRunning,
    #[msg("This was sent before something that already counted")]
    OldAction,
    #[msg("Too soon after the last step or swing")]
    TooSoon,
    #[msg("Something is in the way")]
    Blocked,
    #[msg("This hero has fallen")]
    Dead,
    #[msg("The swing hit nothing")]
    Missed,
    #[msg("This run is not over yet")]
    NotOver,
    #[msg("The monsters are behind the clock, send tick_run first")]
    TicksBehind,
    #[msg("Only the program's upgrade authority may open the bank")]
    NotTheTeam,
    #[msg("HELLER must have 6 decimals and nobody who can mint or freeze it")]
    BadMint,
    #[msg("The faucet only fills a wallet that holds less than 25 HELLER")]
    NotInNeed,
    #[msg("The faucet has run dry")]
    FaucetEmpty,
    #[msg("The vault cannot cover what this run's monsters would pay")]
    VaultShort,
    #[msg("The Usurer only deals at his stall")]
    NoStall,
    #[msg("The Usurer stops lending when the gate opens")]
    StallClosed,
    #[msg("This hero has left the run")]
    Gone,
    #[msg("The gate is not open yet")]
    GateClosed,
    #[msg("Stand in front of the gate to leave")]
    NotAtGate,
    #[msg("What you carry does not cover the toll and your debt")]
    CannotPay,
    #[msg("You would take home less than you asked for")]
    WorseDeal,
    #[msg("One loan per run")]
    InDebt,
    #[msg("A loan is more than nothing and at most twice the purse")]
    BadLoan,
    #[msg("The room's purse is not the one you agreed to")]
    PurseChanged,
    #[msg("The Merchant only buys at his stall")]
    NoMerchant,
    #[msg("You carry none of that")]
    NothingToSell,
    #[msg("The Usurer is not after you")]
    NotHunted,
    #[msg("He does not stop for coins any more")]
    NoMoreThrows,
    #[msg("This seat is not yours to give up")]
    NotYourSeat,
    #[msg("The oracle was already asked where the price heads next")]
    AlreadyAsked,
    #[msg("Not enough fragments of that colour to brew the potion")]
    NoFragments,
    #[msg("No more potions of this kind in this run")]
    NoMorePotions,
    #[msg("There is nothing to heal")]
    Unhurt,
    #[msg("There is no shut chest next to you")]
    NoChest,
    #[msg("Your ability is not ready yet")]
    AbilityResting,
    #[msg("You are not opening a chest")]
    NotOpening,
    #[msg("A blow broke your hold on the chest")]
    Interrupted,
    #[msg("This debtor owes the Usurer nothing more")]
    NothingOwed,
    #[msg("There is no pawn ticket to write out")]
    NoTicket,
    #[msg("That is not a pawn ticket of yours for something to wear")]
    NotYours,
    #[msg("You carry as many of those as a hero can")]
    HandsFull,
    #[msg("You cannot pay for that")]
    TooDear,
    #[msg("You have none of those")]
    NoWare,
    #[msg("That is not something to throw or drink")]
    NotUsed,
    #[msg("No arm in hand, or nothing left in it")]
    NoArm,
    #[msg("A hero in another run is wearing that")]
    WornElsewhere,
    #[msg("A listing needs a price")]
    NoPrice,
    #[msg("The price of that listing has changed")]
    PriceChanged,
    #[msg("A room this small has no bounties")]
    NoBounties,
    #[msg("That hero is not in the dungeon to be hunted")]
    NoSuchHead,
    #[msg("Borrowed HELLER goes on nobody's head")]
    BountyInDebt,
    #[msg("There is as much on that head as the room allows")]
    BountyFull,
    #[msg("Only whoever struck you down can be avenged, and only once")]
    NoRevenge,
    #[msg("You are reeling from a blow")]
    Reeling,
    #[msg("Nothing was asked for")]
    NothingBought,
    #[msg("The bag holds no more of that")]
    BagFull,
    #[msg("That arm rides on your own blows")]
    RidesAlong,
    #[msg("That ticket is on offer on the Pawn Exchange")]
    OnOffer,
    #[msg("There is nothing left in that arm")]
    Spent,
    #[msg("That arm has less left in it than you were shown")]
    NotAsShown,
    #[msg("The Merchant only takes an arm with nothing left in it")]
    NotSpent,
    #[msg("A name has 3 to 16 letters, digits or underscores")]
    BadName,
    #[msg("A name can be changed once a day")]
    RenamedToday,
    #[msg("The name you had has to be given up with it")]
    NameKept,
    #[msg("An errand is taken in the lobby, before the run")]
    NotInLobby,
    #[msg("That errand is sealed already")]
    ErrandSealed,
    #[msg("An errand is dealt once it is sealed")]
    ErrandUnsealed,
    #[msg("Only its reader opens an errand this early")]
    ErrandNotYours,
    #[msg("The errand is still out on the private rollup")]
    ErrandOut,
    #[msg("Only the house pays for the faucet")]
    NotTheHouse,
    #[msg("Nothing left to pay for that blow with")]
    Broke,
}
