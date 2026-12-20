/**
 * The keys of a screen that is touched. Each sends the key it stands for,
 * so the game hears a keyboard whichever way it is played, and nothing in
 * it knows about fingers.
 */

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

/** How far from its middle the stick has to be pushed, as a share of its half width. */
const DEAD = 0.25;

function send(type: "keydown" | "keyup", key: string): void {
  document.body.dispatchEvent(new KeyboardEvent(type, { key, keyCode: CODES[key], bubbles: true }));
}

/** The arrow a finger on the stick asks for, or none near its middle. */
function arrowAt(stick: HTMLElement, { clientX, clientY }: PointerEvent): string | undefined {
  const { left, top, width, height } = stick.getBoundingClientRect();
  const [x, y] = [(clientX - left) / width - 0.5, (clientY - top) / height - 0.5];
  if (Math.hypot(x, y) < DEAD / 2) return undefined;
  if (Math.abs(x) > Math.abs(y)) return x > 0 ? "ArrowRight" : "ArrowLeft";
  return y > 0 ? "ArrowDown" : "ArrowUp";
}

/** Shows the keys on a screen that is touched, and makes them work. */
export function showTouchKeys(): void {
  if (!matchMedia("(pointer: coarse)").matches) return;
  document.body.classList.add("touched");
  const stick = document.getElementById("stick")!;
  let held: string | undefined;
  const hold = (arrow?: string) => {
    if (arrow === held) return;
    if (held) send("keyup", held);
    if (arrow) send("keydown", arrow);
    held = arrow;
    stick.dataset.way = arrow ?? "";
  };
  stick.addEventListener("pointerdown", (event) => {
    stick.setPointerCapture(event.pointerId);
    hold(arrowAt(stick, event));
  });
  stick.addEventListener("pointermove", (event) => {
    if (stick.hasPointerCapture(event.pointerId)) hold(arrowAt(stick, event));
  });
  for (const over of ["pointerup", "pointercancel"]) stick.addEventListener(over, () => hold());

  for (const button of document.querySelectorAll<HTMLElement>("#touch [data-key]")) {
    const key = button.dataset.key!;
    button.addEventListener("pointerdown", (event) => {
      button.setPointerCapture(event.pointerId);
      send("keydown", key);
    });
    for (const over of ["pointerup", "pointercancel"]) {
      button.addEventListener(over, () => send("keyup", key));
    }
  }
}
