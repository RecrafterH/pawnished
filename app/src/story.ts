import { coins } from "./chain/heller";

/** How a run ended for the hero. */
export type Ending = "out" | "fell" | "slain" | "shut";

/** A run's result in coins, as the chain settled it. */
export type Receipt = {
  ending: Ending;
  purse: bigint;
  /** What came back into the wallet. */
  home: bigint;
  borrowed: bigint;
  /** What the Usurer took at the red line. */
  collected: bigint;
  /** What the hero put on other heroes' heads. */
  bounties: bigint;
  /** What the hero carried out as a pawn ticket. */
  trophy?: string;
};

/** A run as the Usurer tells it. */
export type Story = {
  /** The word over it, and the colour it is written in. */
  headline: string;
  colour: string;
  title: string;
  lines: string[];
};

/**
 * Tells a run in the Usurer's voice: a title for how it was played, and a
 * few lines filled in from its receipt. He never says more than the receipt
 * does: every sum in a line is one the chain paid or took.
 */
export function tell(receipt: Receipt): Story {
  const story = plain(receipt);
  if (receipt.bounties === 0n) return story;
  const posted = `You put ${coins(receipt.bounties)} on other heads. I hope it was worth it.`;
  return { ...story, lines: [...story.lines.slice(0, -1), posted, ...story.lines.slice(-1)] };
}

/** The story without what the hero spent on bounties. */
function plain(receipt: Receipt): Story {
  const { ending, purse, home, borrowed, collected, trophy } = receipt;
  const [had, got, lent] = [coins(purse), coins(home), coins(borrowed)];
  const carried = trophy ? [`And you carried ${trophy} out past me. Keep it safe.`] : [];

  if (collected > 0n) {
    const out = ending === "out";
    const after = out
      ? `You still got out, with ${got}.`
      : `What was left of you was worth ${got}.`;
    return {
      headline: "Liquidated",
      colour: "var(--violet)",
      title: "Margin Called",
      lines: [
        `You took ${lent} of my coin, and what you carried fell to my line.`,
        `I collected ${coins(collected)}. ${after}`,
        ...(out ? carried : []),
      ],
    };
  }
  if (ending === "out") {
    const won = home > purse;
    const headline = { headline: "Escaped", colour: "var(--verdigris)" };
    if (borrowed === 0n) {
      return {
        ...headline,
        title: won ? "The Careful Hand" : "The Tourist",
        lines: [
          `You came down with ${had} of your own and asked me for nothing.`,
          won
            ? `You walk out with ${got}. Think what my coin could have made you.`
            : `You walk out with ${got}. The Tollkeeper thanks you.`,
          ...carried,
        ],
      };
    }
    return {
      ...headline,
      title: won ? "The Prompt Payer" : "The Good Customer",
      lines: [
        `You took ${lent} of my coin and brought it back with interest.`,
        won
          ? `You walk out with ${got}. Come back soon.`
          : `You walk out with ${got} of your ${had}. I did better out of it than you.`,
        ...carried,
      ],
    };
  }
  const headline = { headline: "You fell", colour: "var(--ember)" };
  const kept = `You keep ${got} of your ${had}.`;
  if (ending === "slain") {
    return {
      ...headline,
      title: "Somebody's Spoils",
      lines: ["Another debtor struck you down and went through your pockets.", kept],
    };
  }
  if (ending === "shut") {
    return {
      headline: "The gate shut",
      colour: "var(--ember)",
      title: "The Loiterer",
      lines: ["The gate shut and you were still inside. That costs the same as falling.", kept],
    };
  }
  return {
    ...headline,
    title: borrowed > 0n ? "The Failed Speculator" : "The Unlucky",
    lines: [
      borrowed > 0n
        ? `You borrowed ${lent}, went hunting and did not come back up. I was paid first.`
        : "You went down on your own coin and did not come back up.",
      kept,
    ],
  };
}

/** The story as a post: its title and its last word. */
export const post = ({ title, lines }: Story): string =>
  `${title}. “${lines[lines.length - 1]}” The Usurer, #Pawnished`;

const CARD = { width: 1200, height: 675, margin: 72 };
const KEY_ART = "/assets/title/keyart.png";

/** A CSS colour or variable as the canvas wants it. */
function colourOf(value: string): string {
  const name = /^var\((.+)\)$/.exec(value)?.[1];
  return name ? getComputedStyle(document.documentElement).getPropertyValue(name).trim() : value;
}

/** Breaks a line into as many as fit the width. */
function wrap(pen: CanvasRenderingContext2D, text: string, width: number): string[] {
  const rows: string[] = [];
  let row = "";
  for (const word of text.split(" ")) {
    const longer = row ? `${row} ${word}` : word;
    if (row && pen.measureText(longer).width > width) {
      rows.push(row);
      row = word;
    } else row = longer;
  }
  return row ? [...rows, row] : rows;
}

/**
 * Draws the story as a picture to share: the key art, and the Usurer's
 * account over it. The picture comes back as a link that holds it.
 */
export async function card(story: Story, name: string): Promise<string> {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [CARD.width, CARD.height];
  const pen = canvas.getContext("2d")!;
  const art = new Image();
  art.src = KEY_ART;
  await Promise.all([art.decode(), document.fonts.load('700 64px "Pixelify Sans"')]);

  pen.imageSmoothingEnabled = false;
  pen.drawImage(art, 0, 0, CARD.width, CARD.height);
  // The words stand on the dark side of it.
  const shade = pen.createLinearGradient(0, 0, CARD.width, 0);
  shade.addColorStop(0, "rgba(11, 20, 24, 0.94)");
  shade.addColorStop(0.55, "rgba(11, 20, 24, 0.82)");
  shade.addColorStop(1, "rgba(11, 20, 24, 0.25)");
  pen.fillStyle = shade;
  pen.fillRect(0, 0, CARD.width, CARD.height);

  const [left, width] = [CARD.margin, CARD.width * 0.58];
  pen.textBaseline = "top";
  pen.font = '700 44px "Pixelify Sans"';
  pen.fillStyle = colourOf("var(--amber)");
  pen.fillText("PAWN", left, CARD.margin);
  pen.fillStyle = colourOf("var(--bone)");
  pen.fillText("ISHED", left + pen.measureText("PAWN").width, CARD.margin);

  pen.font = '700 64px "Pixelify Sans"';
  pen.fillStyle = colourOf(story.colour);
  pen.fillText(story.headline.toUpperCase(), left, 170);
  pen.font = '700 24px "JetBrains Mono", monospace';
  pen.fillStyle = colourOf("var(--violet)");
  pen.fillText(`THE USURER'S ACCOUNT OF ${name.toUpperCase()}`, left, 262);
  pen.font = '700 46px "Pixelify Sans"';
  pen.fillStyle = colourOf("var(--bone)");
  pen.fillText(story.title, left, 300);

  pen.font = '26px "JetBrains Mono", monospace';
  let y = 380;
  for (const line of story.lines) {
    for (const row of wrap(pen, line, width)) {
      pen.fillText(row, left, y);
      y += 38;
    }
    y += 10;
  }
  return canvas.toDataURL();
}
