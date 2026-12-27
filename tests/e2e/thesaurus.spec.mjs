import { expect, keywords, open, section, suggestions, test } from "./helpers.mjs";

/** A real vocabulary with thousands of concepts, in the form that ERNIE uses. */
const VOCABULARY = new URL("../../data/thesauri/msl-vocabularies.json", import.meta.url).pathname;
const ADDRESS = "**/api/v2/vocabs/thesauri/gcmd-science-keywords";

const openThesaurus = (page) =>
  page.getByRole("button", { name: "Open Thesaurus: GCMD Science Keywords" }).click();
const tags = (page) => section(page, "Thesauri Keywords").locator(".tag");

test.beforeEach(async ({ page }) => {
  await page.route(ADDRESS, (route) => route.fulfill({ path: VOCABULARY }));
  await open(page);
  await openThesaurus(page);
  await expect(page.getByRole("treeitem")).toHaveCount(11);
});

const item = (page, name) => page.getByRole("treeitem", { name, exact: true });

/** The row that the keyboard is on, as screen readers see it. */
const active = (page) =>
  page.getByRole("tree").evaluate((tree) => document.getElementById(tree.getAttribute("aria-activedescendant"))?.textContent);

test("browsing with mouse or finger", async ({ page }) => {
  await expect(item(page, "Material")).toHaveAttribute("aria-expanded", "false");
  await item(page, "Material").click();
  await expect(item(page, "sedimentary rock")).toHaveAttribute("aria-level", "2");
  await item(page, "sedimentary rock").click();
  await item(page, "breccia").click();
  await expect(item(page, "breccia")).toHaveAttribute("aria-checked", "true");

  // The box selects a concept with children, the row only opens it.
  await expect(item(page, "sedimentary rock")).toHaveAttribute("aria-checked", "false");
  await item(page, "sedimentary rock").locator(".tree-box").click();
  await expect(item(page, "sedimentary rock")).toHaveAttribute("aria-checked", "true");

  await page.getByRole("button", { name: "Done" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.getByRole("button", { name: "Open Thesaurus: GCMD Science Keywords" })).toBeFocused();
  const chosen = section(page, "Thesauri Keywords");
  await expect(keywords(chosen, "Material › sedimentary rock")).toHaveText(["breccia"]);
  await expect(keywords(chosen, "Material")).toHaveText(["sedimentary rock"]);
  await page.getByRole("button", { name: "Remove breccia" }).click();
  await expect(tags(page)).toHaveCount(1);
});

test("keywords with the same path stand together", async ({ page }) => {
  await item(page, "Material").click();
  await item(page, "sedimentary rock").click();
  await item(page, "breccia").click();
  await item(page, "sedimentary rock").locator(".tree-box").click();
  await item(page, "conglomerate").click();
  await page.getByRole("button", { name: "Done" }).click();
  const rocks = keywords(section(page, "Thesauri Keywords"), "Material › sedimentary rock");
  await expect(rocks).toHaveText(["breccia", "conglomerate"]);
  await expect(tags(page)).toHaveText(["breccia", "conglomerate", "sedimentary rock"]);
  await expect(rocks.first()).toHaveAttribute("title", "Material › sedimentary rock › breccia");
  // They were not chosen in this order, but the right one goes.
  await page.getByRole("button", { name: "Remove conglomerate" }).click();
  await expect(tags(page)).toHaveText(["breccia", "sedimentary rock"]);
});

test("browsing with the keyboard", async ({ page }) => {
  await expect(page.getByLabel("Search the vocabulary")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("tree")).toBeFocused();
  expect(await active(page)).toBe("Material");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => active(page)).toBe("sedimentary rock");
  await page.keyboard.press("Space");
  await expect(item(page, "sedimentary rock")).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("ArrowLeft");
  await expect.poll(() => active(page)).toBe("Material");
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByRole("treeitem")).toHaveCount(11);
  await page.keyboard.press("End");
  await expect.poll(() => active(page)).toBe("Rock and melt physics");
  await page.keyboard.press("Home");
  await expect.poll(() => active(page)).toBe("Material");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(tags(page)).toHaveCount(1);
});

test("the active row stays visible while moving", async ({ page }) => {
  await page.getByRole("tree").focus();
  await page.keyboard.press("ArrowRight");
  for (let step = 0; step < 3; step += 1) await page.keyboard.press("PageDown");
  const id = await page.getByRole("tree").getAttribute("aria-activedescendant");
  await expect(page.locator(`#${id}`)).toBeInViewport();
});

test("searching", async ({ page }) => {
  const search = page.getByLabel("Search the vocabulary");
  await search.fill("BRECCIA");
  await expect(page.locator('.tree-row[data-hit="true"]').first()).toContainText("breccia");
  await expect(item(page, "Material")).toHaveAttribute("aria-expanded", "true");
  const hits = await page.locator('.tree-row[data-hit="true"]').count();
  await expect(page.getByRole("dialog")).toContainText(`${hits} matches`);

  await search.fill("xyzzy");
  await expect(page.getByText("No concept matches your search.")).toBeVisible();
  await page.getByRole("button", { name: "Clear search" }).click();
  await expect(search).toBeFocused();
  await expect(page.getByRole("treeitem")).toHaveCount(11);
});

test("a large result appears quickly", async ({ page }) => {
  const search = page.getByLabel("Search the vocabulary");
  await search.fill("er");
  await expect(page.locator('.tree-row[data-hit="true"]').first()).toBeVisible();
  const times = await search.evaluate(async (input) => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    const frame = () => new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve)));
    const times = [];
    for (const text of ["re", "er", "re"]) {
      const start = performance.now();
      set.call(input, text);
      input.dispatchEvent(new InputEvent("input", { bubbles: true }));
      await frame();
      await frame();
      times.push(Math.round(performance.now() - start));
    }
    return times;
  });
  console.log(`Search in ${test.info().project.name}: ${times.join(", ")} ms`);
  // Other tests share the processor, so a single slow run says nothing about the tree.
  expect(Math.min(...times)).toBeLessThan(1_000);
});

test("typing finds concepts without opening the tree", async ({ page }) => {
  await page.keyboard.press("Escape");
  const input = page.getByRole("combobox", { name: "GCMD Science Keywords" });
  await input.fill("breccia");
  await suggestions(page).first().click();
  await expect(tags(page)).toHaveCount(1);
  await openThesaurus(page);
  await expect(page.getByRole("dialog")).toContainText("breccia");
  await page.keyboard.press("Escape");
  await tags(page).getByRole("button").click();
  await expect(tags(page)).toHaveCount(0);
  await expect(input).toBeFocused();
});

test("a vocabulary that fails to load can be tried again", async ({ page }) => {
  page.allowProblems();
  await page.route(ADDRESS, (route) => route.fulfill({ status: 503 }));
  await page.reload();
  await openThesaurus(page);
  await expect(page.getByRole("alert")).toContainText("currently unavailable");
  await page.unroute(ADDRESS);
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("tree")).toBeVisible();
});
