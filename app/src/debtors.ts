import { owing } from "./chain/contracts";
import { coins } from "./chain/heller";
import type { Session } from "./chain/session";
import { H_E_A_R_T as HEART, type Hero } from "./generated";
import { element, tag, takeKeys } from "./hud";
import { DEBTORS } from "./heroes";

/** One line of a contract: what it is about, and on the right how it stands. */
function term(about: string, stands: string) {
  const line = tag("p", "", "term");
  line.append(tag("span", about), tag("b", stands));
  return line;
}

/** A debtor's contract with the Usurer, as a sheet of his paper. */
function contract(session: Session, hero: Hero, pick: (hero: Hero) => void) {
  const debtor = DEBTORS[hero];
  const standing = session.standings?.[hero];
  const redeemed = !!standing?.opened && owing(standing) === 0n;
  const sheet = tag("button", "", "contract");
  sheet.classList.toggle("chosen", session.chosen === hero);
  sheet.classList.toggle("redeemed", redeemed);
  sheet.addEventListener("click", () => pick(hero));

  const face = tag("img");
  [face.src, face.alt] = [
    `/assets/portraits/${debtor.sheet}${redeemed ? "_redeemed" : ""}_128.png`,
    "",
  ];
  const who = tag("div", "", "who");
  const words = tag("div");
  words.append(
    tag("b", debtor.name),
    tag("span", `${debtor.calling} · ${debtor.health / HEART} hearts`),
    tag("i", `“${debtor.says}”`),
  );
  // The figure that goes down, beside the face that owes.
  const figure = tag("span", "", "figure");
  figure.style.backgroundImage = `url("/assets/sprites/${debtor.sheet}_48.png")`;
  who.append(face, words, figure);

  const bar = tag("div", "", "bar");
  const paid = tag("div");
  paid.style.width = standing ? `${Number((standing.repaid * 100n) / standing.debt)}%` : "0";
  bar.append(paid);

  // What kind of debt it is heads the sheet: the first words of how they came by it.
  const [kind, ...how] = debtor.debt.split(". ");
  sheet.append(
    tag("small", redeemed ? "Redeemed" : session.chosen === hero ? "Goes down next" : "", "stamp"),
    tag("span", kind, "kind"),
    who,
    tag("span", how.join(". "), "how"),
    ...(standing
      ? [
          term("Owed", `${coins(standing.debt)} HELLER`),
          term("Paid off", coins(standing.repaid)),
          bar,
        ]
      : []),
    term("Collateral", debtor.heirloom.name),
    term("Ability", `${debtor.ability.name} (${debtor.ability.seconds} s)`),
  );
  return sheet;
}

/**
 * The eight debtors side by side, each on their contract, opened from the
 * square on Tab or its button. A click picks who goes down next.
 */
export function showDebtorCards(session: Session, pick: (hero: Hero) => void): void {
  const [page, cards, redeemed] = [
    element("cast"),
    element("cast-cards"),
    element("cast-redeemed"),
  ];
  const heroes = Object.keys(DEBTORS).map(Number) as Hero[];
  const fill = () => {
    const choose = (hero: Hero) => {
      if (!session.canChoose()) return;
      pick(hero);
      fill();
    };
    cards.replaceChildren(...heroes.map((hero) => contract(session, hero, choose)));
    const free = heroes.filter((hero) => {
      const standing = session.standings?.[hero];
      return standing?.opened && owing(standing) === 0n;
    });
    redeemed.textContent = `Redeemed ${free.length} of ${heroes.length}`;
  };
  const open = () => {
    if (session.inRun()) return;
    fill();
    page.hidden = false;
  };
  const shut = () => {
    page.hidden = true;
  };
  element("cast-open").addEventListener("click", open);
  element("cast-shut").addEventListener("click", shut);
  takeKeys(page, (key) => {
    if (key === "Escape" || key === "Enter" || key === "Tab") shut();
  });
  window.addEventListener("keydown", (event) => {
    if (event.key !== "Tab") return;
    // Tab is the page's own key here: it does not walk through the buttons.
    event.preventDefault();
    if (!event.repeat && page.hidden) open();
  });
}
