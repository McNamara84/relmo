import { NO_KEY } from "./addresses.mjs";
import { expect, field, open as openForm, test } from "./helpers.mjs";

const add = (page) => page.getByRole("button", { name: "Add coverage" }).click();

/** Opens the form with a first coverage. */
async function open(page, address) {
  await openForm(page, address);
  await add(page);
}

const openMap = (page, index = 0) => page.getByRole("button", { name: "Choose on the map" }).nth(index).click();
const coordinates = (page, id = 0) =>
  Promise.all(["lat-min", "lng-min", "lat-max", "lng-max"].map((name) => page.locator(`#coverage-${id}-${name}`).inputValue()));
const drawn = (page) => page.evaluate(() => window.stubMap.overlays.size);
const accept = (page) => page.getByRole("button", { name: "Accept", exact: true }).click();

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
  await expect(page.getByText("Nothing chosen yet")).toBeVisible();

  await page.getByText("Point", { exact: true }).click();
  await clickMap(page, 20, 10);
  await expect(page.locator(".map-result")).toContainText("Point: 47.");
  await clickMap(page, -20, 10);
  expect(await drawn(page)).toBe(1);
  await accept(page);

  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.getByRole("button", { name: "Choose on the map" })).toBeFocused();
  const [south, west, north, east] = await coordinates(page);
  expect(Number(south)).toBeCloseTo(47.379, 0);
  expect(Number(west)).toBeCloseTo(3.066, 0);
  expect([north, east]).toEqual(["", ""]);
});

test("a rectangle by clicking two corners in any order", async ({ page }) => {
  await open(page);
  await openMap(page);
  await page.getByText("Rectangle", { exact: true }).click();
  await clickMap(page, 20, 10);
  await expect(page.getByText("opposite corner")).toBeVisible();
  await clickMap(page, -20, -30);
  await accept(page);
  const values = (await coordinates(page)).map(Number);
  [47.379, 3.066, 67.379, 23.066].forEach((expected, index) => expect(values[index]).toBeCloseTo(expected, 0));

  // Opening the map again shows the entry.
  await openMap(page);
  await expect(page.locator(".map-number")).toHaveText("1");
  await expect.poll(() => drawn(page)).toBe(2);
});

test("a rectangle across the 180th meridian", async ({ page }) => {
  await open(page);
  await openMap(page);
  await page.getByText("Rectangle", { exact: true }).click();
  await page.evaluate(() => (window.stubMap.centre = { lat: 0, lng: 170 }));
  await clickMap(page, -20, 10);
  await clickMap(page, 40, -30);
  await expect(page.locator(".map-result")).toContainText(/^Rectangle: \S+, 1\S+ to \S+, -1/);
  await accept(page);
  const [, west, , east] = (await coordinates(page)).map(Number);
  expect(west).toBeCloseTo(160, 0);
  expect(east).toBeCloseTo(-170, 0);

  // The map shows this side of the earth and not the way around the other one.
  await openMap(page);
  await expect.poll(() => page.evaluate(() => window.stubMap.fitted?.west)).toBeCloseTo(145, 0);
  expect(await page.evaluate(() => window.stubMap.fitted.east)).toBeCloseTo(-155, 0);
});

test("the place search says what it is for", async ({ page }) => {
  await open(page);
  await openMap(page);
  await expect(page.getByPlaceholder("Search for place names")).toBeVisible();
});

test("a double click zooms and does not draw", async ({ page }) => {
  await open(page);
  await openMap(page);
  await page.getByText("Point", { exact: true }).click();
  await clickMap(page, 20, 10, { clickCount: 2 });
  expect(await drawn(page)).toBe(0);
});

test("everything works with the keyboard alone", async ({ page, isMobile }) => {
  test.skip(isMobile, "phones have no keyboard");
  await open(page);
  await page.getByRole("button", { name: "Choose on the map" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Point at map centre" })).toBeEnabled();
  await page.getByRole("button", { name: "Point at map centre" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator(".map-result")).toHaveText("Point: 52.379, 13.066");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Use visible area" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator(".map-result")).toHaveText("Rectangle: 40, 0 to 60, 30");
  await page.getByRole("button", { name: "Accept", exact: true }).focus();
  await page.keyboard.press("Enter");
  expect(await coordinates(page)).toEqual(["40", "0", "60", "30"]);
});

test("Escape first takes back the corner, then closes without changes", async ({ page }) => {
  await open(page);
  await field(page, "Latitude min").fill("1");
  await field(page, "Longitude min").fill("2");
  await openMap(page);
  await page.getByText("Rectangle", { exact: true }).click();
  await clickMap(page, 0, 0);
  await page.keyboard.press("Escape");
  await expect(page.getByText("Click the first corner.")).toBeVisible();
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Clear" }).click();
  await expect(page.getByText("Nothing chosen yet")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  expect(await coordinates(page)).toEqual(["1", "2", "", ""]);
});

test("the map shows the other entries with their numbers", async ({ page }) => {
  await open(page);
  await field(page, "Latitude min").fill("1");
  await field(page, "Longitude min").fill("2");
  await add(page);
  await openMap(page, 1);
  await page.getByRole("button", { name: "Point at map centre" }).click();
  await expect(page.locator(".map-pin")).toHaveText(["1", "2"]);
  await accept(page);
  expect(await coordinates(page, 0)).toEqual(["1", "2", "", ""]);
  expect(await coordinates(page, 1)).toEqual(["52.379", "13.066", "", ""]);
});

test("typed coordinates are checked", async ({ page }) => {
  await open(page);
  const latitude = field(page, "Latitude min");
  await latitude.fill("91");
  await latitude.blur();
  await expect(latitude).toHaveAccessibleDescription(/between -90.00 and \+90.00/);
  await latitude.fill("-90");
  await expect(latitude).not.toHaveAttribute("aria-invalid", "true");
  await latitude.fill("52,38");
  await latitude.blur();
  await expect(latitude).not.toHaveAttribute("aria-invalid", "true");

  const largest = field(page, "Latitude max");
  await largest.fill("40");
  await largest.blur();
  await expect(largest).toHaveAccessibleDescription(/must not be smaller/);
  await largest.fill("60");
  await expect(largest).not.toHaveAttribute("aria-invalid", "true");
});

test("without a key the form explains what still works", async ({ page }) => {
  await open(page, `http://${NO_KEY}/relmo/`);
  await openMap(page);
  await expect(page.getByRole("alert")).toContainText("is not set up");
  await expect(page.locator("#map-canvas")).toBeHidden();
});

test("a rejected key and a missing connection are explained", async ({ page }) => {
  page.allowProblems();
  await page.route("https://maps.googleapis.com/**", (route) => route.abort(), { times: 1 });
  await open(page);
  await openMap(page);
  await expect(page.getByRole("alert")).toContainText("could not be loaded");
  await page.getByRole("button", { name: "Cancel" }).click();

  // The second attempt loads the script anew.
  await openMap(page);
  await expect(page.getByRole("button", { name: "Point at map centre" })).toBeEnabled();
  await page.evaluate(() => window.gm_authFailure());
  await expect(page.getByRole("alert")).toContainText("rejected the key of this server");
});
