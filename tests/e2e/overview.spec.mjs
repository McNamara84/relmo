import { GEM, PROXY } from "./addresses.mjs";
import {
  action,
  addPerson,
  expect,
  expectAccessible,
  field,
  fillRequired,
  load,
  open,
  reference,
  section,
  test,
} from "./helpers.mjs";

const WIDE = { width: 1440, height: 900 };
const overview = (page) => page.getByRole("navigation", { name: "Sections" });
const links = (page) => overview(page).getByRole("link");
const toggle = (page) => overview(page).getByRole("button");
/** The entry of a section. Its name goes on with the state. */
const entry = (page, name) => links(page).filter({ hasText: name });
const current = (page) => overview(page).locator("[aria-current]");
const OPEN = "(required, still open)";
const COMPLETE = "(complete)";
const WRONG = "(has a mistake)";

/** The names of all sections with this state. */
async function withState(page, state) {
  const names = await links(page).evaluateAll((all) => all.map((link) => link.innerText.replace(/\s+/g, " ").trim()));
  const mark = { [OPEN]: "* ", [COMPLETE]: "✓ ", [WRONG]: "! " }[state];
  return names.filter((name) => name.endsWith(state)).map((name) => name.slice(mark.length, -state.length - 1));
}

const editions = [
  ["the standard edition", undefined, 12],
  ["the edition for MSL", `http://${PROXY}/relmo-msl/`, 14],
  ["the edition for models of the gravity field", `http://${GEM}/relmo-gem/`, 13],
];
for (const [name, address, count] of editions) {
  test(`${name} has the same sections in the overview and in the form`, async ({ page }) => {
    await page.setViewportSize(WIDE);
    await open(page, address);
    const compare = async (count) => {
      await expect(links(page)).toHaveCount(count);
      const headings = await page.locator("main > section h2").allInnerTexts();
      expect(await overview(page).locator(".overview-link > .min-w-0").allInnerTexts()).toEqual(headings);
      const ids = await page.locator("main > section").evaluateAll((all) => all.map(({ id }) => `#${id}`));
      expect(await links(page).evaluateAll((all) => all.map((link) => link.getAttribute("href")))).toEqual(ids);
    };
    await compare(count);
    if (address?.includes("gem")) {
      for (const type of ["Static", "Temporal", "Topographic"]) {
        await field(page, "Model type").selectOption(type);
        await compare(count + 1);
      }
    }
  });
}

test("the overview shows what is missing, complete or wrong", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await open(page);
  expect(await withState(page, OPEN)).toEqual([
    "Resource Information",
    "Authors",
    "Descriptions",
    "Licenses and Rights",
  ]);
  expect(await withState(page, COMPLETE)).toEqual([]);

  // What somebody is still typing is not wrong yet.
  const year = field(page, "Publication Year");
  await year.pressSequentially("20");
  await expect(entry(page, "Resource Information")).toContainText(OPEN);
  await year.blur();
  await expect(entry(page, "Resource Information")).toContainText(WRONG);
  await year.fill("");
  await year.blur();
  await expect(entry(page, "Resource Information")).toContainText(OPEN);

  await fillRequired(page);
  await field(page, "Date created").blur();
  await expect(entry(page, "Dates")).toContainText(COMPLETE);
  expect(await withState(page, OPEN)).toEqual([]);
  expect(await withState(page, COMPLETE)).toEqual([
    "Resource Information",
    "Authors",
    "Descriptions",
    "Dates",
    "Licenses and Rights",
  ]);

  // An entry that somebody has only added is no reason to complain.
  await page.locator("#funding-add").click();
  await expect(entry(page, "Funding Reference")).toHaveText(/^\s*Funding Reference$/);
  await field(section(page, "Funding Reference"), "Grant Number").fill("42");
  await expect(entry(page, "Funding Reference")).toContainText(OPEN);
  const keyword = page.locator("#thesaurus-science");
  await keyword.fill("no such keyword");
  await expect(entry(page, "Thesauri Keywords")).not.toContainText(WRONG);
  await keyword.blur();
  await expect(entry(page, "Thesauri Keywords")).toContainText(WRONG);
});

test("a model needs no data source", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await open(page, `http://${GEM}/relmo-gem/`);
  expect(await withState(page, OPEN)).not.toContain("Data Sources");
  await page.locator("#source-add").click();
  expect(await withState(page, OPEN)).not.toContain("Data Sources");
  await load(page, reference("gravity-static.xml"));
  await expect(entry(page, "Data Sources")).toContainText(COMPLETE);
});

for (const [size, isWide] of [
  ["next to the form", true],
  ["in a menu", false],
]) {
  test(`an entry leads to its section, ${size}`, async ({ page }) => {
    if (isWide) await page.setViewportSize(WIDE);
    await open(page);
    await load(page, reference("full.xml"));
    for (const name of ["Dates", "Licenses and Rights", "Funding Reference", "Authors", "Resource Information"]) {
      if (!isWide) await toggle(page).click();
      await entry(page, name).click();
      const heading = page.getByRole("heading", { name, exact: true });
      await expect(heading).toBeFocused();
      await expect(current(page)).toContainText(name);
      if (!isWide) {
        await expect(entry(page, name)).toBeHidden();
        await expect(toggle(page)).toContainText(name);
      }
      // The bars do not cover the heading.
      const isOnTop = await heading.evaluate((heading) => {
        const { left, top, height } = heading.getBoundingClientRect();
        return document.elementFromPoint(left + 5, top + height / 2) === heading;
      });
      expect(isOnTop, name).toBe(true);
    }
    expect(new URL(page.url()).hash).toBe("");
  });
}

test("the overview follows the page", async ({ page }) => {
  // Without a graphics card, WebKit needs up to 0.1 seconds to draw each step.
  test.slow();
  await open(page);
  await load(page, reference("full.xml"));
  await expect(toggle(page)).toContainText(/Resource Information\s*1 of 12/);
  const names = await page.evaluate(async () => {
    const names = new Set();
    const end = document.documentElement.scrollHeight - innerHeight;
    for (let place = 0; place < end + 50; place += 50) {
      scrollTo({ top: place, behavior: "instant" });
      for (let frame = 0; frame < 2; frame += 1) await new Promise(requestAnimationFrame);
      names.add(document.querySelector(".overview-name").textContent.trim());
    }
    return [...names];
  });
  // Everything had its turn, also what never gets to the top.
  expect(names).toEqual(await page.locator("main > section h2").allInnerTexts());
  await expect(toggle(page)).toContainText("12 of 12");
});

test("the menu with the sections closes again", async ({ page }) => {
  await open(page);
  const button = toggle(page);
  await expect(button).toHaveAccessibleName("Sections: Resource Information 1 of 12");
  await expect(links(page).first()).toBeHidden();
  await button.click();
  await expect(button).toHaveAttribute("aria-expanded", "true");
  await expect(links(page).first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(links(page).first()).toBeHidden();
  await expect(button).toBeFocused();
  await button.click();
  await page.mouse.click(5, 500);
  await expect(links(page).first()).toBeHidden();
  await expect(button).toHaveAttribute("aria-expanded", "false");
});

test("the bar at the bottom has one row on phones, and clearing is far away", async ({ page, isMobile }) => {
  await open(page);
  const bar = page.getByRole("region", { name: "Save and submit" });
  const names = () => bar.getByRole("button").evaluateAll((all) => all.map((it) => it.innerText.trim()));
  const all = ["Save as JSON-LD", "Load", "Feedback", "Clear"];
  expect((await bar.boundingBox()).height).toBeLessThan(70);
  if (!isMobile) {
    expect(await names()).toEqual(["Submit", "Save as XML", ...all]);
    return;
  }
  expect(await names()).toEqual(["Submit", "Save", "More"]);
  await bar.getByRole("button", { name: "More" }).click();
  expect(await names()).toEqual(["Submit", "Save", "More", ...all]);
  await expect(bar.getByText("Autosave ready")).toBeVisible();
  await page.keyboard.press("Escape");
  expect(await names()).toEqual(["Submit", "Save", "More"]);
  await expect(bar.getByRole("button", { name: "More" })).toBeFocused();
  await action(page, "load");
  await page.keyboard.press("Escape");
  await expect(bar.getByRole("button", { name: "More" })).toBeFocused();
  expect(await names()).toEqual(["Submit", "Save", "More"]);
});

test("everybody sees that a draft could not be saved", async ({ page }) => {
  page.allowProblems();
  await open(page);
  await page.route("**/api/v2/drafts**", (route) => route.fulfill({ status: 503 }));
  await field(page, "Title").fill("Seismic data");
  const bar = page.getByRole("region", { name: "Save and submit" });
  await expect(bar.locator("p:visible:not(.sr-only)")).toContainText("Autosave failed");
});

test("the focus never hides behind the bars", async ({ page, isMobile }) => {
  test.skip(isMobile, "phones have no keyboard");
  await open(page);
  for (const [width, height] of [
    [1440, 700],
    [1000, 700],
    [500, 700],
  ]) {
    await page.setViewportSize({ width, height });
    for (const key of ["Tab", "Shift+Tab"]) {
      await page.locator(key === "Tab" ? "#source-doi" : "#license").focus();
      for (let step = 0; step < 45; step += 1) {
        await page.keyboard.press(key);
        const hidden = () => page.evaluate(() => {
          const element = document.activeElement;
          if (!element.closest("main")) return null;
          const { left, top, width, height } = element.getBoundingClientRect();
          const above = document.elementFromPoint(left + width / 2, top + Math.min(height / 2, 20));
          return element.contains(above) ? null : `${element.id || element.outerHTML} below ${above?.className}`;
        });
        // In a date field, Safari reports the focus a moment later, and only then the page scrolls.
        await expect.poll(hidden, { message: `${key} at ${width} px`, timeout: 2000 }).toBeNull();
      }
    }
  }
});

test("the page stays where it is while the focus is in the bars", async ({ page, isMobile }) => {
  test.skip(isMobile, "phones have no keyboard");
  await open(page);
  const place = () => page.evaluate(() => Math.round(scrollY));
  const walk = async (start, steps) => {
    await page.evaluate(() => scrollTo({ top: 300, behavior: "instant" }));
    await page.locator(start).evaluate((element) => element.focus({ preventScroll: true }));
    for (let step = 0; step < steps; step += 1) {
      await page.keyboard.press("Tab");
      expect(await place(), `${start}, step ${step}`).toBe(300);
    }
  };
  for (const width of [1440, 1000, 500]) {
    await page.setViewportSize({ width, height: 520 });
    await walk(".logo-gfz", 2);
    await walk("#action-submit", 2);
  }
  // Open menus reach far over the page.
  for (const [width, menu, steps] of [
    [1440, "#menu-help", 2],
    [500, "#action-more", 2],
    [500, ".menu-toggle", 5],
  ]) {
    await page.setViewportSize({ width, height: 520 });
    await page.locator(menu).focus();
    await page.keyboard.press("Enter");
    await expect(page.locator(menu)).toHaveAttribute("aria-expanded", "true");
    await walk(menu, steps);
    await expect(page.locator(menu)).toHaveAttribute("aria-expanded", "true");
    await page.locator(menu).press("Enter");
    await expect(page.locator(menu)).toHaveAttribute("aria-expanded", "false");
  }
  // The list with the sections scrolls on its own.
  await toggle(page).focus();
  await page.evaluate(() => scrollTo({ top: 300, behavior: "instant" }));
  await page.keyboard.press("Enter");
  for (let step = 0; step < 12; step += 1) {
    await page.keyboard.press("Tab");
    await expect(links(page).nth(step)).toBeFocused();
    await expect(links(page).nth(step)).toBeInViewport({ ratio: 1 });
    expect(await place()).toBe(300);
  }
});

for (const theme of ["light", "dark"]) {
  test(`the overview and the menus follow the rules in ${theme} mode`, async ({ page, isMobile }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await open(page);
    await fillRequired(page);
    await field(page, "Version").fill("wrong");
    await field(page, "Version").blur();
    await addPerson(page, "Alpha");
    await toggle(page).click();
    await expect(entry(page, "Resource Information")).toContainText(WRONG);
    await expectAccessible(page);
    await page.keyboard.press("Escape");
    if (isMobile) {
      await page.locator("#action-more").click();
      await expectAccessible(page);
      await page.keyboard.press("Escape");
    }
    await page.setViewportSize(WIDE);
    await expectAccessible(page);
  });
}
