// Finds words in the guide and marks them, without changing the page.

const ALL = "guide-found";
const CURRENT = "guide-current";
let found = [];

/** Marks every place with this text and returns how many there are. */
export function find(id, query) {
  found = [];
  const root = document.getElementById(id);
  const wanted = query.trim().toLowerCase();
  if (root && wanted.length > 1) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node.data.toLowerCase();
      for (let at = text.indexOf(wanted); at >= 0; at = text.indexOf(wanted, at + wanted.length)) {
        const range = document.createRange();
        range.setStart(node, at);
        range.setEnd(node, Math.min(at + wanted.length, node.length));
        found.push(range);
      }
    }
  }
  mark(ALL, found);
  mark(CURRENT, []);
  return found.length;
}

/** Scrolls to one of the places. */
export function goTo(index) {
  const range = found[index];
  if (!range) return;
  mark(CURRENT, [range]);
  range.startContainer.parentElement.scrollIntoView({ block: "center" });
}

/** Older browsers cannot mark text this way. They still count and scroll. */
function mark(name, ranges) {
  if (globalThis.CSS?.highlights) CSS.highlights.set(name, new Highlight(...ranges));
}
