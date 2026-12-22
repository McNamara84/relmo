// Leaving a field can show a message or add a tag, which moves everything below.
// If that happens between pressing and releasing the mouse button, the button that
// was meant moves away and the click gets lost. So such changes wait here.

let pressed = false;
let waiting = [];

addEventListener("pointerdown", () => (pressed = true), true);
for (const name of ["pointerup", "pointercancel"]) {
  addEventListener(
    name,
    () =>
      // The click follows directly after "pointerup".
      setTimeout(() => {
        pressed = false;
        waiting.splice(0).forEach((resolve) => resolve());
      }),
    true,
  );
}

/** Resolves as soon as no mouse button, pen or finger is down. */
export function pointerReleased() {
  return pressed ? new Promise((resolve) => waiting.push(resolve)) : Promise.resolve();
}
