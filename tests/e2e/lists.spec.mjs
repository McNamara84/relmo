import { expect, field, load, open, reference, section, test } from "./helpers.mjs";

/** Heading, id and name of the button that adds, name of the one that removes, first field. */
const LISTS = [
  ["Spatial and Temporal Coverages", "coverage-add", "Add coverage", "Remove coverage 1", "Latitude min"],
  ["Funding Reference", "funding-add", "Add funding", "Remove funding 1", "Funder"],
  ["Related work", "related-add", "Add related work", /^Remove related work entry/, "Relation"],
];

test.beforeEach(async ({ page }) => open(page));

for (const [name, id, add, remove, first] of LISTS) {
  test(`the list "${name}" starts as a single line`, async ({ page, isMobile }) => {
    const list = section(page, name);
    const button = page.locator(`#${id}`);
    await expect(list).toContainText("0 entries");
    await expect(list.getByRole("listitem")).toHaveCount(0);
    if (!isMobile) expect((await list.boundingBox()).height).toBeLessThan(70);

    await button.click();
    await expect(list).toContainText("1 entry");
    await expect(field(list, first)).toBeFocused();
    await button.click();
    await expect(list.getByRole("button", { name: add })).toHaveCount(1);
    await button.click();
    // Nobody should have to scroll back to the heading of a long list.
    await list.getByRole("button", { name: add }).last().click();
    await expect(list).toContainText("4 entries");

    for (let count = 3; count >= 0; count -= 1) {
      await list.getByRole("button", { name: remove }).first().click();
      await expect(list).toContainText(`${count} ${count === 1 ? "entry" : "entries"}`);
    }
    await expect(button).toBeFocused();
  });
}

test("lists without entries stay empty after loading and clearing", async ({ page }) => {
  const isEmpty = async () => {
    for (const [name] of LISTS) await expect(section(page, name)).toContainText("0 entries");
  };
  await load(page, reference("full.xml"));
  await expect(section(page, "Funding Reference")).toContainText("2 entries");
  await load(page, reference("authors.xml"));
  await isEmpty();
  await page.locator("#funding-add").click();
  await page.getByRole("button", { name: "Clear", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
  await isEmpty();
});

test.describe("on a tablet", () => {
  test.use({ viewport: { width: 1024, height: 768 }, hasTouch: true });

  test("only the help button opens the help", async ({ page }) => {
    const list = section(page, "Funding Reference");
    await list.getByRole("heading").click();
    await expect(page.getByRole("dialog")).toBeHidden();
    await page.locator("#funding-add").click();
    await expect(list).toContainText("1 entry");
    await list.getByRole("button", { name: "Help: Funding Reference" }).click();
    await expect(page.getByRole("dialog")).toBeVisible();
  });
});
