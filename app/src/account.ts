import { coins } from "./chain/heller";
import { Refused } from "./chain/errors";
import { nameFault, Taken } from "./chain/names";
import type { Session } from "./chain/session";
import { element, tag, takeKeys } from "./hud";
import { NAME_MAX } from "./generated";
import { canSignIn, sendCode, signedInAs, signIn, signOut } from "./signin";
import { connect, disconnect, wallets } from "./wallet";

const short = (address: string) => `${address.slice(0, 4)}…${address.slice(-4)}`;

/** How long the copy button says that it has copied. */
const COPIED_MS = 1200;
const explorer = (address: string) =>
  `https://explorer.solana.com/address/${address}?cluster=devnet`;

/** How many digits a code has, and how long to wait before asking for another. */
const CODE_DIGITS = 6;
const RESEND_SECONDS = 30;

/** What the title was asked for, to be shown as soon as the panel is up. */
let asked: "email" | "wallet" | undefined;
let open: (() => void) | undefined;
/** What Enter does in the field that is up. */
let onEnter: (() => void) | undefined;

/** Opens the account's panel as soon as there is one: the title asks before the game is up. */
export function askToSignIn(how: "email" | "wallet" = "email"): void {
  asked = how;
  open?.();
}

function button(label: string, act: () => void, quiet = true): HTMLButtonElement {
  const made = tag("button", label, quiet ? "quiet" : "");
  made.addEventListener("click", act);
  return made;
}

const row = (...buttons: HTMLElement[]) => {
  const made = tag("div", "", "row");
  made.append(...buttons);
  return made;
};

/** A field to type in, what the browser may fill it with, and what Enter does in it. */
function field(type: string, fills: AutoFill, hint: string, length: number, enter: () => void) {
  const input = Object.assign(tag("input"), { type, placeholder: hint, maxLength: length });
  input.autocomplete = fills;
  onEnter = enter;
  return input;
}

/**
 * A box for each digit of the code, over one field that takes the typing, a
 * paste, or the code a phone offers from the e-mail. A full code is handed on.
 */
function codeBoxes(wrong: boolean, full: (code: string) => void) {
  const input = field("text", "one-time-code", "", CODE_DIGITS, () => full(input.value));
  input.inputMode = "numeric";
  const boxes = Array.from({ length: CODE_DIGITS }, () => tag("i"));
  const show = () => {
    input.value = input.value.replace(/\D/g, "");
    boxes.forEach((box, at) => {
      box.textContent = input.value[at] ?? "";
      box.className = at === Math.min(input.value.length, CODE_DIGITS - 1) ? "next" : "";
    });
  };
  input.addEventListener("input", () => {
    made.classList.remove("wrong");
    show();
    full(input.value);
  });
  const made = tag("label", "", wrong ? "code wrong" : "code");
  made.append(...boxes, input);
  show();
  return { made, input };
}

/**
 * Whose coin is at stake: a guest's, kept in this browser, that of whoever
 * signed in with an e-mail address, or that of a wallet the player brought.
 * The corner of the bar says which, and opens the panel that changes it. It
 * can only change between runs.
 */
export function showAccount(session: Session): void {
  const [page, body, name] = [element("account"), element("account-body"), element("account-name")];

  /** Runs one step of signing in, and says why if it did not work. */
  const attempt = async (step: () => Promise<void>, failed: string, back: () => void) => {
    body.replaceChildren(tag("p", "One moment…", "waiting"));
    try {
      await step();
    } catch (error) {
      console.warn(error);
      back();
      body.prepend(tag("p", failed, "error"));
    }
  };

  /** Asks for an address and sends a code there. */
  const askEmail = () => {
    const send = () => {
      const address = email.value.trim();
      if (!email.checkValidity() || address === "") return email.focus();
      sendTo(address);
    };
    const email = field("email", "email", "you@example.com", 254, send);
    body.replaceChildren(
      tag("p", "Your wallet on every browser.", "lead"),
      tag("label", "E-mail"),
      email,
      row(button("Send code", send, false), button("Back", draw)),
      tag("p", "We e-mail you a 6-digit code. No password.", "small"),
    );
    email.focus();
  };

  /** Sends a code to an address, and asks for it. */
  const sendTo = (address: string) =>
    void attempt(
      async () => {
        await sendCode(address);
        askCode(address, Date.now());
      },
      "No code could be sent to that address.",
      askEmail,
    );

  /** Signs in whoever types in the code that was sent. */
  const askCode = (address: string, sentAt: number, wrong = false) => {
    const enter = (code: string) => {
      if (code.length < CODE_DIGITS) return;
      void attempt(
        async () => {
          const { wallet } = await signIn(address, code);
          await session.use(wallet);
          draw();
        },
        "That code is wrong or has expired. Check the newest e-mail, or send a new one.",
        () => askCode(address, sentAt, true),
      );
    };
    const code = codeBoxes(wrong, enter);
    // Another code can be asked for once the first has had time to arrive.
    const again = button("Send it again", () => sendTo(address));
    const wait = () => {
      const left = RESEND_SECONDS - Math.floor((Date.now() - sentAt) / 1000);
      again.disabled = left > 0;
      again.textContent =
        left > 0 ? `Send it again in 0:${String(left).padStart(2, "0")}` : "Send it again";
      if (left > 0 && again.isConnected) setTimeout(wait, 1000);
    };
    body.replaceChildren(
      tag("p", `Sent to ${address}.`, "lead"),
      tag("label", "6-digit code"),
      code.made,
      row(
        button("Sign in", () => enter(code.input.value), false),
        again,
        button("Change e-mail", askEmail),
      ),
    );
    wait();
    code.input.focus();
  };

  /** Offers the wallets this browser has. They are looked up now, as they can turn up late. */
  const choose = () => {
    const found = wallets();
    if (found.length === 0) {
      return body.replaceChildren(
        tag("p", "There is no Solana wallet in this browser."),
        row(button("Back", draw)),
      );
    }
    body.replaceChildren(
      tag("p", "Set your wallet to devnet first, then pick it."),
      row(
        ...found.map((wallet) =>
          button(wallet.name, async () => {
            try {
              await session.use(await connect(wallet));
            } catch (error) {
              // Turned down in the wallet, most likely: still a guest.
              console.warn(error);
            }
            draw();
          }),
        ),
        button("Back", draw),
      ),
    );
  };

  /** A wallet's address, short, with a button that copies all of it and a way to look it up. */
  const wallet = (address: string) => {
    const copy = button("Copy", () => {
      void navigator.clipboard.writeText(address).then(() => {
        copy.textContent = "Copied";
        setTimeout(() => (copy.textContent = "Copy"), COPIED_MS);
      });
    });
    copy.title = "Copy the whole address";
    const look = Object.assign(tag("a", "View on Explorer"), {
      href: explorer(address),
      target: "_blank",
      rel: "noopener",
    });
    const made = tag("p", "", "wallet");
    made.append(tag("span", "Wallet"), tag("code", short(address)), copy, look);
    return made;
  };

  /** Asks for a name, and takes it for the wallet. */
  const askName = (fault = "") => {
    const take = async () => {
      const wanted = name.value.trim();
      const wrong = nameFault(wanted);
      if (wrong) return askName(wrong);
      body.replaceChildren(tag("p", "One moment…", "waiting"));
      try {
        await session.rename(wanted);
        draw();
      } catch (error) {
        console.warn(error);
        // The program's own reason is short enough to show. Anything else is not for the player.
        const why = error instanceof Refused || error instanceof Taken ? error.message : "";
        askName(why || "That did not work. Try again.");
      }
    };
    const name = field("text", "off", session.name(), NAME_MAX, () => void take());
    body.replaceChildren(
      tag("p", "What the others call you.", "lead"),
      tag("label", "Name"),
      name,
      ...(fault ? [tag("p", fault, "error")] : []),
      row(
        button("Take this name", () => void take(), false),
        button("Back", draw),
      ),
      tag(
        "p",
        "3 to 16 letters, digits or underscores. Nobody else has yours. It is written on Solana for all to read, and can be changed once a day.",
        "small",
      ),
    );
    name.focus();
  };

  /** Lets go of whoever plays, and goes on as a guest. */
  const leave = (goodbye: () => Promise<void>) => () =>
    void goodbye()
      .catch(console.warn)
      .then(() => session.use())
      .then(draw);

  const draw = () => {
    const [connected, email] = [session.connected(), signedInAs()];
    onEnter = undefined;
    write();
    const holds =
      session.pocket === undefined ? "" : `${coins(session.pocket)} HELLER in this wallet.`;
    // Who plays is said at any time. It can only change between runs, and
    // not while the page is still finding out whether one is on.
    const fixed = !session.canChangeWallet();
    const later = tag(
      "p",
      "You can change it once you are back on the square, between runs.",
      "small",
    );
    if (connected) {
      const came = session.broughtOver;
      const tickets = came?.tickets === 1 ? "1 pawn ticket" : `${came?.tickets} pawn tickets`;
      const what = [
        ...(came?.heller ? [`${coins(came.heller)} HELLER`] : []),
        ...(came?.tickets ? [tickets] : []),
      ].join(" and ");
      return body.replaceChildren(
        tag("p", session.name(), "lead"),
        tag("p", email ? `Signed in as ${email}` : "Playing for your own wallet", "small"),
        wallet(connected),
        tag("p", holds),
        ...(came ? [tag("p", `${what} came over from your guest account.`, "small")] : []),
        fixed
          ? later
          : row(
              button("Change name", () => askName()),
              button(email ? "Sign out" : "Disconnect", leave(email ? signOut : disconnect)),
            ),
      );
    }
    const guest = [
      tag("p", session.name(), "lead"),
      tag(
        "p",
        "A guest account. Its wallet was made in this browser and lives only here.",
        "small",
      ),
      wallet(session.wallet()),
      tag("p", holds),
    ];
    if (fixed) return body.replaceChildren(...guest, later);
    body.replaceChildren(
      ...guest,
      tag(
        "p",
        canSignIn
          ? "Sign in, and you play for a wallet that follows you to every browser. Your HELLER and pawn tickets come along, and you can take a name."
          : "Connect a wallet to play for it. Your HELLER and pawn tickets come along, and you can take a name.",
        "small",
      ),
      row(
        ...(canSignIn ? [button("Sign in with e-mail", askEmail, false)] : []),
        button("Connect a wallet", choose),
      ),
    );
  };

  /** Who plays, in the corner of the bar. */
  const write = () => {
    const connected = session.connected();
    name.textContent = session.name();
    // A guest is told so wherever the bar shows, and what that means.
    element("account-note").textContent = connected ? "" : "this browser only";
  };

  open = () => {
    if (session.inRun()) return;
    draw();
    page.hidden = false;
    // A guest who asked on the title is taken straight to it.
    if (asked && !session.connected() && session.canChangeWallet()) {
      if (asked === "wallet") choose();
      else if (canSignIn) askEmail();
    }
    asked = undefined;
    // The page may still be finding its way when the panel opens. Then it
    // only says who plays, and is drawn again once that can be changed.
    if (session.canChangeWallet()) return;
    const settle = setInterval(() => {
      if (page.hidden) return clearInterval(settle);
      if (!session.canChangeWallet()) return;
      clearInterval(settle);
      draw();
    }, 500);
  };
  const shut = () => {
    page.hidden = true;
    write();
  };
  element("account-open").addEventListener("click", open);
  element("account-shut").addEventListener("click", shut);
  page.addEventListener("click", (event) => {
    if (event.target === page) shut();
  });
  // The panel has the keys while it is up, so nothing typed reaches the game.
  takeKeys(page, (key) => {
    if (key === "Escape") shut();
    if (key === "Enter") onEnter?.();
  });
  write();
  if (asked) open();
}
