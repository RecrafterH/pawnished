/**
 * The keys of a screen that is touched. Each sends the key it stands for,
 * so the game hears a keyboard whichever way it is played, and nothing in
 * it knows about fingers.
 */

/** Whether the page is played with fingers: then the keys are on the screen, and nothing names a key. */
export const TOUCHED = matchMedia("(pointer: coarse)").matches;

/** Phaser reads a key by its number, the page by its name. */
const CODES: Record<string, number> = {
  ArrowLeft: 37,
  ArrowUp: 38,
  ArrowRight: 39,
  ArrowDown: 40,
  " ": 32,
  b: 66,
  c: 67,
  e: 69,
  q: 81,
  r: 82,
  t: 84,
  v: 86,
};

function send(type: "keydown" | "keyup", key: string): void {
  document.body.dispatchEvent(new KeyboardEvent(type, { key, keyCode: CODES[key], bubbles: true }));
}

/** Shows the keys on a screen that is touched, and makes them work. */
export function showTouchKeys(): void {
  if (!TOUCHED) return;
  document.body.classList.add("touched");
  // Only a phone is offered the game for its home screen: a computer's browser would show an install button.
  document.head.append(
    Object.assign(document.createElement("link"), {
      rel: "manifest",
      href: "/manifest.webmanifest",
    }),
  );
  // A button that is tapped needs no key named on it.
  for (const button of document.querySelectorAll("button")) {
    const named = button.textContent!.trim().match(/^\S+ · (.+)$/);
    if (named) button.textContent = named[1];
  }
  for (const button of document.querySelectorAll<HTMLElement>("#touch [data-key]")) {
    const key = button.dataset.key!;
    button.addEventListener("pointerdown", (event) => {
      send("keydown", key);
      // Held, the key stays down even if the finger slides off it.
      button.setPointerCapture(event.pointerId);
    });
    for (const over of ["pointerup", "pointercancel"]) {
      button.addEventListener(over, () => send("keyup", key));
    }
  }
}
