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

// What gets the focus has to be visible. Safari overlooks that the bars cover a part of the
// page, and Firefox is content with a part of the element. With a mouse or a finger, nothing
// may move before the click has arrived.

let isPointing = false;
addEventListener("pointerdown", () => (isPointing = true), true);
for (const name of ["click", "keydown"]) {
  addEventListener(name, () => (isPointing = false), true);
}

addEventListener("focusin", ({ target }) => {
  if (isPointing || target.matches("main") || target.closest("dialog")) return;
  if (target.closest("#overview-list")) revealEntry(target);
  else target.scrollIntoView({ block: "nearest", behavior: "instant" });
});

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

/** The section that somebody has chosen, as long as nobody has scrolled since. */
let shown = null;

/** Scrolls to a section and moves the focus to its heading. */
export function showSection(id) {
  const section = document.getElementById(id);
  section.scrollIntoView({ block: "start", behavior: "instant" });
  section.querySelector("h2").focus({ preventScroll: true });
  shown = { id, at: scrollY };
  // The page may not have moved at all.
  dispatchEvent(new Event("scroll"));
}

/** Calls `report` with the id of the section that somebody is looking at, whenever it is a
 * different one. */
export function watchSections(report) {
  const form = document.getElementById("form");
  let last;
  const look = () => {
    if (shown && Math.abs(scrollY - shown.at) > 1) shown = null;
    const id = shown?.id ?? sectionInView(form);
    if (id && id !== last) report((last = id));
  };
  let isWaiting = false;
  const lookSoon = () => {
    if (isWaiting) return;
    isWaiting = true;
    requestAnimationFrame(() => {
      isWaiting = false;
      look();
    });
  };
  addEventListener("scroll", lookSoon, { passive: true });
  addEventListener("resize", lookSoon);
  new ResizeObserver(lookSoon).observe(form);
}

/** Scrolls the overview to the current section. */
export function revealCurrent() {
  const entry = document.querySelector("#overview-list [aria-current]");
  if (entry) revealEntry(entry);
}

/** Scrolls the overview to one of its entries, but never the page. */
function revealEntry(entry) {
  const list = document.getElementById("overview-list");
  const top = list.getBoundingClientRect().top + list.clientTop;
  const bottom = top + list.clientHeight;
  const place = entry.getBoundingClientRect();
  if (place.top < top) list.scrollTop -= top - place.top;
  if (place.bottom > bottom) list.scrollTop += place.bottom - bottom;
}

function sectionInView(form) {
  const sections = [...form.querySelectorAll(":scope > section")];
  if (!sections.length) return null;
  // The bars at the top of the page cover this much, see the style sheet.
  const top = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) + 1;
  // The last sections can never get to the top. So on the last screen, the line that counts
  // moves down to the end of the window.
  const page = document.documentElement;
  const rest = page.scrollHeight - innerHeight - scrollY;
  const line = top + (innerHeight - top) * Math.max(0, 1 - Math.max(0, rest) / innerHeight);
  const passed = sections.filter((section) => section.getBoundingClientRect().top <= line);
  return (passed.at(-1) ?? sections[0]).id;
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
