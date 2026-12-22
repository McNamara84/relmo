import { addPerson, addPersons, expect, expectAccessible, expectNoSidewaysScrolling, open, test, texts } from "./helpers.mjs";

async function fillForm(page, t = texts("en")) {
  await addPerson(page, "Alpha", t);
  await page.getByRole("button", { name: t("authors.addPerson") }).click();
  await page.getByLabel(t("authors.contactPersonLabel")).check();
  await page.getByLabel(t("contactPersons.email")).fill("wrong");
  await page.getByLabel(t("authors.affiliations")).fill("GFZ Helmholtz Centre for Geosciences");
  await page.keyboard.press("Enter");
  await page.getByLabel(t("relmo.map.latMin")).fill("91");
  await page.getByLabel(t("coverage.description")).focus();
}

for (const theme of ["light", "dark"]) {
  test(`form and dialogs follow the rules (${theme})`, async ({ page }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await open(page);
    await expectAccessible(page);
    await fillForm(page);
    await expectAccessible(page);

    await page.getByRole("button", { name: "Open Thesaurus" }).click();
    await page.getByLabel("Search the vocabulary").fill("coal");
    await page.locator('.tree-row[data-hit="true"] .tree-box').first().click();
    await expectAccessible(page);
    await page.keyboard.press("Escape");

    await page.getByRole("button", { name: "Choose on the map" }).click();
    await page.getByRole("button", { name: "Point at map centre" }).click();
    await expectAccessible(page);
  });
}

// The texts differ in length, so every language has to fit.
for (const language of ["en", "de", "fr"]) {
  test.describe(`in the language "${language}"`, () => {
    test.use({ locale: language });

    test("a narrow window needs no sideways scrolling", async ({ page }) => {
      const t = texts(language);
      await page.setViewportSize({ width: 320, height: 640 });
      await open(page);
      await expect(page.locator("html")).toHaveAttribute("lang", language);
      await fillForm(page, t);
      await expectNoSidewaysScrolling(page);
      await page.getByRole("button", { name: t("relmo.menu") }).click();
      await expectNoSidewaysScrolling(page);

      await page.getByRole("button", { name: t("keywords.thesaurus.button") }).click();
      await page.getByLabel(t("relmo.tree.search")).fill("coal");
      await expect(page.locator('.tree-row[data-hit="true"]').first()).toBeVisible();
      await expectNoSidewaysScrolling(page);
      await page.keyboard.press("Escape");

      await page.getByRole("button", { name: t("relmo.map.open") }).click();
      await expect(page.getByRole("button", { name: t("relmo.map.pointCentre") })).toBeEnabled();
      await expectNoSidewaysScrolling(page);
    });
  });
}

test("long names keep enough space on a phone", async ({ page, isMobile }) => {
  test.skip(!isMobile, "only narrow windows are affected");
  await open(page);
  await addPersons(page, "Hinterhuber-Freudenstein");
  const name = page.locator("#author-0").getByText("Hinterhuber-Freudenstein");
  expect((await name.boundingBox()).width).toBeGreaterThan(180);
});
