import { chosen, expect, field, open, section, suggestions, test } from "./helpers.mjs";

test.beforeEach(async ({ page }) => open(page));

const freeKeywords = (page) => section(page, "Free Keywords").locator(".tag");

test("free keywords are separated by commas", async ({ page }) => {
  const input = page.getByRole("combobox", { name: "Free Keywords" });
  await input.fill("seismology, gravity,");
  await input.pressSequentially("Gravity");
  await page.keyboard.press("Enter");
  await expect(freeKeywords(page)).toHaveText(["seismology", "gravity"]);
  await input.fill("left behind");
  await input.blur();
  await expect(freeKeywords(page)).toHaveCount(3);
  await page.getByRole("button", { name: "Remove gravity" }).click();
  await expect(freeKeywords(page)).toHaveText(["seismology", "left behind"]);
});

test("free keywords from a CSV file", async ({ page }) => {
  await page.getByRole("button", { name: "Upload CSV File" }).click();
  const dialog = page.getByRole("dialog", { name: "Upload CSV file" });
  const accept = dialog.getByRole("button", { name: "Import keywords" });
  const choose = (name, text) =>
    page.locator("#csv-file").setInputFiles({ name, mimeType: "text/plain", buffer: Buffer.from(text) });
  await expect(accept).toBeDisabled();
  await choose("keywords.txt", "one,two");
  await expect(dialog.getByRole("alert")).toContainText("Please choose a CSV file");
  await choose("large.csv", "x".repeat(1024 * 1024 + 1));
  await expect(dialog.getByRole("alert")).toContainText("less than 1 MB");
  await choose("keywords.csv", 'one, two\r\nthree\nOne\n"four, five";"a ""six"""\n');
  await expect(dialog).toContainText("5 keywords");
  await accept.click();
  await expect(dialog).toBeHidden();
  await expect(freeKeywords(page)).toHaveText(["one", "two", "three", "four, five", 'a "six"']);
});

test("umlauts of an older CSV file survive", async ({ page }) => {
  await page.getByRole("button", { name: "Upload CSV File" }).click();
  const buffer = Buffer.from("Gerölle,Böden", "latin1");
  await page.locator("#csv-file").setInputFiles({ name: "old.csv", mimeType: "text/csv", buffer });
  await page.getByRole("button", { name: "Import keywords" }).click();
  await expect(freeKeywords(page)).toHaveText(["Gerölle", "Böden"]);
});

test("instruments are chosen from the list", async ({ page }) => {
  const input = page.getByRole("combobox", { name: "Used Instruments" });
  await input.fill("gauge");
  await suggestions(page).filter({ hasText: /Weighing gauge/ }).click();
  await input.fill("SPEKTROMETER");
  await suggestions(page).filter({ hasText: /groß/ }).click();
  const instruments = section(page, "Used Instruments");
  await expect(instruments.locator(".tag")).toHaveCount(2);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Remove Weighing gauge" }).click();
  await expect(instruments.locator(".tag")).toHaveCount(1);
  // What is not in the list does not disappear without a message.
  await input.fill("my own instrument");
  await page.keyboard.press("Tab");
  await expect(input).toHaveAccessibleDescription(/“my own instrument” is not part of the dataset/);
  await page.getByRole("button", { name: "Save as XML" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(input).toBeFocused();
});

test("a long list says how many entries fit", async ({ page }) => {
  await page.route("**/api/v2/vocabs/pid4inst/instruments", (route) =>
    route.fulfill({
      json: Array.from({ length: 120 }, (_, index) => ({
        pid: `21.11157/${index}`,
        pidType: "Handle",
        name: `Seismometer ${index}`,
      })),
    }),
  );
  await page.reload();
  await page.getByRole("combobox", { name: "Used Instruments" }).fill("seismometer");
  await expect(suggestions(page)).toHaveCount(50);
  await expect(section(page, "Used Instruments")).toContainText("50 of 120 matches");
});

test("the type of an identifier is recognised", async ({ page }) => {
  const works = section(page, "Related work");
  await works.getByRole("button", { name: "Add related work" }).click();
  await expect(field(works, "Relation")).toBeFocused();
  await field(works, "Relation").selectOption({ label: "Cites" });
  const identifier = field(works, "Identifier");
  const type = field(works, "Identifier type");
  await identifier.fill("https://example.org/article");
  await expect(chosen(type)).toHaveText("URL");
  await identifier.fill("10.1029/2020jb020000");
  await expect(chosen(type)).toHaveText("DOI");
  await identifier.fill("10.26259/raid.98a");
  await expect(chosen(type)).toHaveText("RAiD");

  // What somebody chooses in the meantime stays, but it is checked.
  await identifier.fill("10.1029/2020jb020001");
  await type.selectOption({ label: "URL" });
  await page.waitForTimeout(800);
  await expect(chosen(type)).toHaveText("URL");
  await identifier.blur();
  await expect(identifier).toHaveAttribute("aria-invalid", "true");
});

test("a type that accepts almost anything does not hide the right one", async ({ page }) => {
  // These are the patterns of ERNIE.
  await page.route("**/api/v2/validation/identifiertypes/active", (route) =>
    route.fulfill({
      json: {
        identifierTypes: [
          { name: "PMID", pattern: "^\\d{1,9}$" },
          { name: "RRID", pattern: "^(?:RRID:)?[a-z]+[_:][a-z0-9_:-]+$" },
          { name: "URL", pattern: "^https?:\\/\\/.+$" },
        ],
      },
    }),
  );
  await page.reload();
  const works = section(page, "Related work");
  await works.getByRole("button", { name: "Add related work" }).click();
  const identifier = field(works, "Identifier");
  const type = field(works, "Identifier type");
  await identifier.fill("PMID:12345678");
  await expect(chosen(type)).toHaveText("PMID");
  await identifier.fill("RRID:AB_2298772");
  await expect(chosen(type)).toHaveText("RRID");
});

test("related works can be sorted and removed", async ({ page }) => {
  const works = section(page, "Related work");
  for (const name of ["a", "b"]) {
    await works.getByRole("button", { name: "Add related work" }).click();
    await field(works, "Identifier").last().fill(`https://example.org/${name}`);
    await works.getByRole("button", { name: `Edit related work entry: https://example.org/${name}` }).click();
  }
  await page.getByRole("button", { name: "Move entry up: https://example.org/b" }).click();
  const cards = works.locator("ol > li");
  await expect(cards.first()).toContainText("https://example.org/b");
  await page.getByRole("button", { name: "Remove related work entry: https://example.org/b" }).click();
  await expect(cards).toHaveCount(1);
});

test("a funder from the list has an identifier, another one does not", async ({ page }) => {
  const funding = section(page, "Funding Reference");
  await funding.getByRole("button", { name: "Add funding" }).click();
  const funder = funding.getByRole("combobox", { name: "Funder" });
  await funder.fill("forschungs");
  await suggestions(page).filter({ hasText: /Deutsche Forschungsgemeinschaft/ }).click();
  await expect(funding).toContainText("Crossref Funder ID 501100001659");
  await funder.fill("My own foundation");
  await expect(funding).not.toContainText("Crossref Funder ID");
  await field(funding, "Award URI").fill("no address");
  await field(funding, "Award URI").blur();
  await expect(field(funding, "Award URI")).toHaveAttribute("aria-invalid", "true");
  await field(funding, "Award URI").fill("10.35802/218300");
  await field(funding, "Award URI").blur();
  await expect(field(funding, "Award URI")).not.toHaveAttribute("aria-invalid", "true");

  await funding.getByRole("button", { name: "Add funding" }).click();
  await expect(funding.getByRole("listitem", { name: "Funding 2" })).toBeVisible();
  await page.getByRole("button", { name: "Remove funding 2" }).click();
  await expect(funding.getByRole("listitem", { name: "Funding 2" })).toHaveCount(0);
});

test("the list of funders is only loaded when it is needed", async ({ page }) => {
  let requests = 0;
  await page.route("**/data/funders.json", (route) => {
    requests += 1;
    return route.fulfill({ json: [{ crossRefId: "1", name: "Foundation" }] });
  });
  await page.reload();
  await expect(page.locator("#funding")).toBeVisible();
  expect(requests).toBe(0);
  // This leads to the field of the funder.
  await page.getByRole("button", { name: "Add funding" }).click();
  const funder = section(page, "Funding Reference").getByRole("combobox", { name: "Funder" });
  await funder.fill("found");
  await expect(suggestions(page)).toHaveCount(1);
  await funder.fill("foundation");
  expect(requests).toBe(1);
});

test("times need a time zone, dates alone do not", async ({ page }) => {
  const coverage = section(page, "Spatial and Temporal Coverages");
  await coverage.getByRole("button", { name: "Add coverage" }).click();
  const zone = field(coverage, "Timezone");
  await field(coverage, "Start date").fill("2025-07-01");
  await field(coverage, "End date").fill("2025-12-01");
  await expect(zone).not.toHaveAttribute("aria-required", "true");
  await field(coverage, "Start time").fill("10:00");
  await field(coverage, "End time").fill("10:00");
  await zone.selectOption("Europe/Berlin");
  // The offset is that of the start: summer time.
  await expect(chosen(zone)).toContainText("UTC+02:00");
  await field(coverage, "Start date").fill("2025-01-01");
  await expect(chosen(zone)).toContainText("UTC+01:00");
});
