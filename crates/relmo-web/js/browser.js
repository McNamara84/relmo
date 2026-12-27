// What Rust cannot do on its own, or only in a cumbersome way.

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

/** Whether the whole text fits to a regular expression from ERNIE. */
export function fits(pattern, text) {
  if (!pattern) return false;
  try {
    return new RegExp(`^(?:${pattern})$`, "i").exec(text)?.[0] === text;
  } catch (error) {
    console.warn(`ERNIE sent a pattern that is not valid: ${pattern}`, error);
    return false;
  }
}

/** Names of all time zones, such as "Europe/Berlin". */
export function timeZones() {
  const zones = Intl.supportedValuesOf("timeZone");
  return zones.includes("UTC") ? zones : [...zones, "UTC"];
}

export function localTimeZone() {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

/** The date on this computer, such as "2026-01-31". */
export function today() {
  const now = new Date();
  return new Date(now - now.getTimezoneOffset() * 60_000).toISOString().slice(0, 10);
}

/** Day and time on this computer for the name of a file, such as "20260131_140500". */
export function timestamp() {
  const now = new Date();
  const local = new Date(now - now.getTimezoneOffset() * 60_000).toISOString();
  return local.slice(0, 19).replace(/[-:]/g, "").replace("T", "_");
}

/** The offset from UTC that a time zone has on a day, such as "+01:00".
 *
 * An empty date stands for today and an empty time for noon. */
export function offsetOf(zone, date, time) {
  try {
    const day = date || today();
    const local = Date.parse(`${day}T${time || "12:00"}Z`);
    // The offset depends on the moment and the moment on the offset. The second step
    // is only wrong for times that do not exist because the clock skips them.
    const guess = local - minutesAt(zone, local) * 60_000;
    const minutes = minutesAt(zone, guess);
    const digits = (number) => String(number).padStart(2, "0");
    const size = Math.abs(minutes);
    return `${minutes < 0 ? "-" : "+"}${digits(Math.floor(size / 60))}:${digits(size % 60)}`;
  } catch {
    return "";
  }
}

const formats = new Map();

function minutesAt(zone, moment) {
  let format = formats.get(zone);
  if (!format) {
    // Creating one is slow, and the list of time zones needs hundreds.
    format = new Intl.DateTimeFormat("en-US", { timeZone: zone, timeZoneName: "longOffset" });
    formats.set(zone, format);
  }
  const name = format.formatToParts(moment).find((part) => part.type === "timeZoneName").value;
  const [, sign, hours, minutes] = name.match(/^GMT(?:([+-])(\d\d):(\d\d))?/);
  return sign ? (sign === "-" ? -1 : 1) * (Number(hours) * 60 + Number(minutes)) : 0;
}

/** Hands a text to the browser as a file to save. */
export function download(name, type, text) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([text], { type }));
  link.download = name;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}

/** Shows a <dialog> until the program removes it. */
export function openDialog(dialog) {
  dialog.showModal();
  // Pressing Escape twice closes every dialog, whether the program wants it or not.
  dialog.addEventListener("close", () => dialog.isConnected && dialog.showModal());
}

/** The content of a file, or nothing if it cannot be read.
 *
 * Nearly all files are in UTF-8. What is not came from an older program: XML files say what
 * they use, and spreadsheets on Windows write their own code page. */
export async function textOf(file) {
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    const [first, second] = bytes;
    if (first === 0xff && second === 0xfe) return new TextDecoder("utf-16le").decode(bytes);
    if (first === 0xfe && second === 0xff) return new TextDecoder("utf-16be").decode(bytes);
    try {
      // The start of a longer file can end in the middle of a letter.
      return new TextDecoder("utf-8", { fatal: true }).decode(bytes, { stream: true });
    } catch {
      const start = new TextDecoder("latin1").decode(bytes.subarray(0, 200));
      const [, name = "windows-1252"] = start.match(/^<\?xml[^>]*\sencoding=["']([\w-]+)/) ?? [];
      return new TextDecoder(name === "UTF-8" ? "windows-1252" : name).decode(bytes);
    }
  } catch {
    return null;
  }
}

/** Lower case without accents, for searching. */
export function folded(text) {
  return text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
}

/** Sends JSON to the server at once, even if the page is about to close.
 *
 * Browsers only finish small requests of a page that is gone, and refuse to begin others
 * that way. */
export function send(method, address, text) {
  const body = new TextEncoder().encode(text);
  const headers = { "Content-Type": "application/json" };
  return fetch(address, { method, headers, body, keepalive: body.length < 60_000 });
}

/** Calls `hide` when the page may be about to close, and `leave` when it certainly is. If
 * that returns true, the browser asks whether to stay. */
export function watchLeaving(hide, leave) {
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") hide();
  });
  addEventListener("pagehide", () => hide());
  addEventListener("beforeunload", (event) => {
    if (leave()) event.preventDefault();
  });
}

/** Day and time the way that the reader's language writes them. */
export function formatted(moment, language, withDay) {
  const date = new Date(moment);
  const style = withDay ? { dateStyle: "medium", timeStyle: "short" } : { timeStyle: "short" };
  return Number.isNaN(date.valueOf()) ? "" : new Intl.DateTimeFormat(language, style).format(date);
}

/** Keeps an element where it is on the screen while the page changes above it. Call this
 * right before the change.
 *
 * Browsers try the same on their own, but not all of them, and not always with the element
 * that somebody has just used. */
export function keepInPlace(id) {
  const top = () => document.getElementById(id)?.getBoundingClientRect().top;
  const before = top();
  let frames = 3;
  const correct = () => {
    const moved = top() - before;
    if (Math.abs(moved) >= 1) scrollBy({ top: moved, behavior: "instant" });
    if (--frames > 0) requestAnimationFrame(correct);
  };
  requestAnimationFrame(correct);
}
