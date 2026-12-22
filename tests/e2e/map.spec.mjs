import { NO_KEY } from "./addresses.mjs";
import { expect, open, test } from "./helpers.mjs";

const openMap = (page, index = 0) => page.getByRole("button", { name: "Auf der Karte wählen" }).nth(index).click();
const coordinates = (page, id = 0) =>
  Promise.all(["lat-min", "lng-min", "lat-max", "lng-max"].map((name) => page.locator(`#coverage-${id}-${name}`).inputValue()));
const drawn = (page) => page.evaluate(() => window.stubMap.overlays.size);
const accept = (page) => page.getByRole("button", { name: "Übernehmen", exact: true }).click();

/** Clicks relative to the middle of the map. The stub shows two pixels per degree. */
async function clickMap(page, x, y, options) {
  const box = await page.locator("#map-canvas").boundingBox();
  await page.mouse.click(box.x + box.width / 2 + x, box.y + box.height / 2 + y, options);
  // Longer than the time that separates a click from a double click.
  await page.waitForTimeout(200);
}

test("a point by clicking", async ({ page }) => {
  await open(page);
  await openMap(page);
  await expect(page.locator("#map-canvas")).toHaveAttribute("data-map-type", "satellite");
  await clickMap(page, 0, 0);
  await expect(page.getByText("Noch nichts gewählt")).toBeVisible();

  await page.getByText("Punkt", { exact: true }).click();
  await clickMap(page, 20, 10);
  await expect(page.locator(".map-result")).toContainText("Punkt: 47.");
  await clickMap(page, -20, 10);
  expect(await drawn(page)).toBe(1);
  await accept(page);

  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.getByRole("button", { name: "Auf der Karte wählen" })).toBeFocused();
  const [south, west, north, east] = await coordinates(page);
  expect(Number(south)).toBeCloseTo(47.379, 0);
  expect(Number(west)).toBeCloseTo(3.066, 0);
  expect([north, east]).toEqual(["", ""]);
});

test("a rectangle by clicking two corners in any order", async ({ page }) => {
  await open(page);
  await openMap(page);
  await page.getByText("Rechteck", { exact: true }).click();
  await clickMap(page, 20, 10);
  await expect(page.getByText("gegenüberliegende Ecke")).toBeVisible();
  await clickMap(page, -20, -30);
  await accept(page);
  const values = (await coordinates(page)).map(Number);
  [47.379, 3.066, 67.379, 23.066].forEach((expected, index) => expect(values[index]).toBeCloseTo(expected, 0));

  // Opening the map again shows the entry.
  await openMap(page);
  await expect(page.locator(".map-number")).toHaveText("1");
  await expect.poll(() => drawn(page)).toBe(2);
});

test("a double click zooms and does not draw", async ({ page }) => {
  await open(page);
  await openMap(page);
  await page.getByText("Punkt", { exact: true }).click();
  await clickMap(page, 20, 10, { clickCount: 2 });
  expect(await drawn(page)).toBe(0);
});

test("everything works with the keyboard alone", async ({ page, isMobile }) => {
  test.skip(isMobile, "phones have no keyboard");
  await open(page);
  await page.getByRole("button", { name: "Auf der Karte wählen" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Punkt in Kartenmitte" })).toBeEnabled();
  await page.getByRole("button", { name: "Punkt in Kartenmitte" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator(".map-result")).toHaveText("Punkt: 52.379, 13.066");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Ausschnitt übernehmen" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator(".map-result")).toHaveText("Rechteck: 40, 0 bis 60, 30");
  await page.getByRole("button", { name: "Übernehmen", exact: true }).focus();
  await page.keyboard.press("Enter");
  expect(await coordinates(page)).toEqual(["40", "0", "60", "30"]);
});

test("Escape first takes back the corner, then closes without changes", async ({ page }) => {
  await open(page);
  await page.getByLabel("Breitengrad min").fill("1");
  await page.getByLabel("Längengrad min").fill("2");
  await openMap(page);
  await page.getByText("Rechteck", { exact: true }).click();
  await clickMap(page, 0, 0);
  await page.keyboard.press("Escape");
  await expect(page.getByText("Klicken Sie auf die erste Ecke.")).toBeVisible();
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.getByRole("button", { name: "Leeren" }).click();
  await expect(page.getByText("Noch nichts gewählt")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  expect(await coordinates(page)).toEqual(["1", "2", "", ""]);
});

test("the map shows the other entries with their numbers", async ({ page }) => {
  await open(page);
  await page.getByLabel("Breitengrad min").fill("1");
  await page.getByLabel("Längengrad min").fill("2");
  await page.getByRole("button", { name: "Abdeckung hinzufügen" }).click();
  await openMap(page, 1);
  await page.getByRole("button", { name: "Punkt in Kartenmitte" }).click();
  await expect(page.locator(".map-pin")).toHaveText(["1", "2"]);
  await accept(page);
  expect(await coordinates(page, 0)).toEqual(["1", "2", "", ""]);
  expect(await coordinates(page, 1)).toEqual(["52.379", "13.066", "", ""]);
});

test("typed coordinates are checked", async ({ page }) => {
  await open(page);
  const latitude = page.getByLabel("Breitengrad min");
  await latitude.fill("91");
  await latitude.blur();
  await expect(latitude).toHaveAccessibleDescription(/zwischen -90.00 und \+90.00/);
  await latitude.fill("-90");
  await expect(latitude).not.toHaveAttribute("aria-invalid", "true");
});

test("without a key the form explains what still works", async ({ page }) => {
  await open(page, `http://${NO_KEY}/relmo/`);
  await openMap(page);
  await expect(page.getByRole("alert")).toContainText("nicht eingerichtet");
  await expect(page.locator("#map-canvas")).toBeHidden();
});

test("a rejected key and a missing connection are explained", async ({ page }) => {
  page.allowProblems();
  await page.route("https://maps.googleapis.com/**", (route) => route.abort(), { times: 1 });
  await open(page);
  await openMap(page);
  await expect(page.getByRole("alert")).toContainText("konnte nicht geladen werden");
  await page.getByRole("button", { name: "Abbrechen" }).click();

  // The second attempt loads the script anew.
  await openMap(page);
  await expect(page.getByRole("button", { name: "Punkt in Kartenmitte" })).toBeEnabled();
  await page.evaluate(() => window.gm_authFailure());
  await expect(page.getByRole("alert")).toContainText("Schlüssel dieses Servers abgelehnt");
});
