import { addPersons, expect, expectAccessible, expectNoSidewaysScrolling, open, test } from "./helpers.mjs";

async function fillForm(page) {
  await addPersons(page, "Alpha");
  await page.getByRole("button", { name: "Person hinzufügen" }).click();
  await page.getByLabel("Kontaktperson").check();
  await page.getByLabel("E-Mail-Adresse").fill("wrong");
  await page.getByLabel("Affiliations").fill("GFZ Helmholtz-Zentrum für Geoforschung");
  await page.keyboard.press("Enter");
  await page.getByLabel("Breitengrad min").fill("91");
  await page.getByLabel("Beschreibung").focus();
}

for (const theme of ["light", "dark"]) {
  test(`form and dialogs follow the rules (${theme})`, async ({ page }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await open(page);
    await expectAccessible(page);
    await fillForm(page);
    await expectAccessible(page);

    await page.getByRole("button", { name: "Thesaurus öffnen" }).click();
    await page.getByLabel("Vokabular durchsuchen").fill("coal");
    await page.locator('.tree-row[data-hit="true"] .tree-box').first().click();
    await expectAccessible(page);
    await page.keyboard.press("Escape");

    await page.getByRole("button", { name: "Auf der Karte wählen" }).click();
    await page.getByRole("button", { name: "Punkt in Kartenmitte" }).click();
    await expectAccessible(page);
  });
}

test("a narrow window needs no sideways scrolling", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await open(page);
  await fillForm(page);
  await expectNoSidewaysScrolling(page);
  await page.getByRole("button", { name: "Menü" }).click();
  await expectNoSidewaysScrolling(page);

  await page.getByRole("button", { name: "Thesaurus öffnen" }).click();
  await page.getByLabel("Vokabular durchsuchen").fill("coal");
  await expect(page.locator('.tree-row[data-hit="true"]').first()).toBeVisible();
  await expectNoSidewaysScrolling(page);
  await page.keyboard.press("Escape");

  await page.getByRole("button", { name: "Auf der Karte wählen" }).click();
  await expect(page.getByRole("button", { name: "Punkt in Kartenmitte" })).toBeEnabled();
  await expectNoSidewaysScrolling(page);
});

test("long names keep enough space on a phone", async ({ page, isMobile }) => {
  test.skip(!isMobile, "only narrow windows are affected");
  await open(page);
  await addPersons(page, "Hinterhuber-Freudenstein");
  const name = page.locator("#author-0").getByText("Hinterhuber-Freudenstein");
  expect((await name.boundingBox()).width).toBeGreaterThan(180);
});
