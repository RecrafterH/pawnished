/** The colour that marks each seat's hero for the others, under their feet and in the list of who is in. */
export const SEAT_COLOURS = [
  0x8fb8ff, 0x9fe38f, 0xffd670, 0xd3a0ff, 0x7fe0d6, 0xffab70, 0xf5a6d2, 0xc9d1d1,
];

const BOT_NAMES = ["Bex", "Odo", "Hale", "Mira", "Tunk", "Vesper", "Quill", "Dross"];
/** What the bot in a seat is called: a name that says what it is. */
export const botName = (seat: number) => `BOT ${BOT_NAMES[seat]}`;
