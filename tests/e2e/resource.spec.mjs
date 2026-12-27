import { chosen, expect, field, open, section, test } from "./helpers.mjs";

test.beforeEach(async ({ page }) => open(page));

const resource = (page) => section(page, "Resource Information");

test("the year lies between 1901 and 2155", async ({ page }) => {
  const year = field(page, "Publication Year");
  for (const [value, isRight] of [
    ["1900", false],
    ["1901", true],
    ["2156", false],
    ["2155", true],
    ["26", false],
  ]) {
    await year.fill(value);
    await year.blur();
    await expect(page.locator('#year[aria-invalid="true"]')).toHaveCount(isRight ? 0 : 1);
  }
});

test("the version is checked", async ({ page }) => {
  const version = field(page, "Version");
  await version.fill("1.0.0");
  await version.blur();
  await expect(version).toHaveAttribute("aria-invalid", "true");
  await version.fill(" 1.2 ");
  await version.blur();
  await expect(version).toHaveValue("1.2");
  await expect(version).not.toHaveAttribute("aria-invalid", "true");
});

test("further titles have a type and can be removed", async ({ page }) => {
  await field(page, "Title").fill("Main");
  await page.getByRole("button", { name: "Add another title" }).click();
  await expect(field(page, "Additional title")).toBeFocused();
  await page.keyboard.type("Other");
  await expect(chosen(field(page, "Title Type"))).toHaveText("Alternative Title");
  await page.getByRole("button", { name: "Remove additional title" }).click();
  await expect(field(page, "Additional title")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Add another title" })).toBeFocused();
});

test("a long title is visible as a whole and stays one line of text", async ({ page }) => {
  const title = field(page, "Title");
  const height = (await title.boundingBox()).height;
  await title.fill("A long title");
  expect((await title.boundingBox()).height).toBe(height);
  await title.press("Enter");
  await expect(title).toHaveValue("A long title");
  const words = Array(12).fill("Geochemistry of the drill core\n").join("");
  await title.fill(words);
  await expect(title).toHaveValue(words.replaceAll("\n", " "));
  expect((await title.boundingBox()).height).toBeGreaterThan(height * 1.5);
  expect(await title.evaluate((element) => element.scrollHeight - element.clientHeight)).toBeLessThanOrEqual(0);
});

test("the licenses depend on the type of the resource", async ({ page }) => {
  const type = field(page, "Resource Type");
  const license = field(page, "License");
  await expect(license).toBeDisabled();
  await type.selectOption("Dataset");
  await expect(chosen(license)).toContainText("CC-BY-4.0");
  await type.selectOption("Software");
  await expect(license).toContainText("MIT");
  await expect(license).toBeEnabled();
});

test("metadata of a published dataset can be used again", async ({ page }) => {
  await field(page, "Title").fill("Will be replaced");
  await page.getByLabel(/^Re-use metadata/).fill("https://doi.org/10.5880/gfz.1.2.2026.001");
  await page.route("**/api/v2/doi/lookup/**", (route) =>
    route.fulfill({
      json: {
        found: true,
        doi: "10.5880/gfz.1.2.2026.001",
        attributes: {
          titles: [{ title: "A published dataset" }, { title: "Its subtitle", titleType: "AlternativeTitle" }],
          publicationYear: 2024,
          types: { resourceTypeGeneral: "Dataset" },
          creators: [
            {
              name: "Müller, Eva",
              nameType: "Personal",
              givenName: "Eva",
              familyName: "Müller",
              affiliation: [{ name: "Institute without a ROR" }],
              nameIdentifiers: [],
            },
          ],
          // Not the spelling of ERNIE, and without an identifier.
          rightsList: [{ rights: "CC BY 4.0", rightsUri: "http://creativecommons.org/licenses/by/4.0" }],
          descriptions: [{ description: "What was measured.<br><br>And <i>why</i>.", descriptionType: "Abstract" }],
          dates: [{ date: "2019/2021", dateType: "Collected" }],
          sizes: ["15 files"],
          publisher: "Another Publisher",
        },
      },
    }),
  );
  await page.getByRole("button", { name: "Import metadata from an existing DOI" }).click();
  const dialog = page.getByRole("dialog", { name: "Pre-fill from DOI" });
  await expect(dialog).toContainText("A published dataset");
  await expect(dialog).toContainText("Müller");
  await expect(dialog.locator("#left-out").getByRole("listitem")).toHaveText([/Another Publisher$/, "Sizes: 15 files"]);
  await expect(dialog.locator("#changed")).toContainText("2019/2021 (Collected) → 2019-01-01/2021-12-31");

  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(field(page, "Title")).toHaveValue("Will be replaced");
  await page.getByRole("button", { name: "Import metadata from an existing DOI" }).click();
  await dialog.getByRole("button", { name: "Apply" }).click();

  await expect(field(page, "Title")).toHaveValue("A published dataset");
  await expect(field(page, "Additional title")).toHaveValue("Its subtitle");
  await expect(field(page, "Publication Year")).toHaveValue("2024");
  await expect(page.getByRole("textbox", { name: "Abstract" })).toHaveValue("What was measured.\n\nAnd why.");
  await expect(page.locator("#authors")).toContainText("Institute without a ROR");
  await expect(chosen(field(page, "License"))).toContainText("CC-BY-4.0");
  await expect(page.getByText("This license is currently not allowed")).toBeHidden();
  // The new dataset gets a DOI of its own.
  await expect(field(page, "DOI")).toHaveValue("");
  await expect(field(page, "Start date")).toHaveValue("2019-01-01");
  await expect(field(page, "End date")).toHaveValue("2021-12-31");
});

test("an unknown DOI is explained", async ({ page }) => {
  const source = page.getByLabel(/^Re-use metadata/);
  await page.route("**/api/v2/doi/lookup/**", (route) => route.fulfill({ json: { found: false } }));
  for (const doi of ["nonsense", "10.5880/unknown"]) {
    await source.fill(doi);
    await page.keyboard.press("Enter");
    await expect(page.locator("#source-doi-status")).not.toBeEmpty();
    await expect(page.getByRole("dialog")).toBeHidden();
  }
});

test("a new version of a published dataset", async ({ page }) => {
  const answers = { "10.5880/known": { found: true, attributes: { version: "1.4" } } };
  await page.route("**/api/v2/doi/lookup/**", (route) => {
    const doi = decodeURIComponent(route.request().url().split("/lookup/")[1]);
    return route.fulfill({ json: answers[doi] ?? { found: false } });
  });
  const doi = field(resource(page), "DOI");
  await expect(doi).not.toBeEditable();
  await page.getByRole("button", { name: "Edit submission DOI" }).click();
  await expect(doi).toBeFocused();
  await doi.fill("10.1234/other");
  await doi.blur();
  await expect(doi).toHaveAttribute("aria-invalid", "true");
  await doi.fill("10.5880/unknown");
  await doi.blur();
  await expect(doi).toHaveAttribute("aria-invalid", "true");
  await expect(doi).toHaveAccessibleDescription(/not in public DataCite records/);
  await doi.fill("10.5880/known");
  await expect(doi).not.toHaveAttribute("aria-invalid", "true");
  await doi.blur();
  const version = field(page, "Version");
  await expect(version).toHaveValue("2.0");
  await version.fill("1.4");
  await expect(version).toHaveAttribute("aria-invalid", "true");
  await expect(version).toHaveAccessibleDescription(/requires version 2\.0/);
  await version.fill("2.0");
  await expect(version).not.toHaveAttribute("aria-invalid", "true");
});

test("descriptions open and close", async ({ page }) => {
  const methods = page.getByRole("button", { name: "Methods", exact: true });
  await expect(methods).toHaveAttribute("aria-expanded", "false");
  await methods.click();
  const text = page.getByRole("textbox", { name: "Methods" });
  await text.fill("How it was measured.");
  await page.getByRole("button", { name: /^Methods/ }).click();
  await expect(text).toBeHidden();
  await expect(page.getByRole("button", { name: /^Methods/ })).toHaveAccessibleName("Methods filled in");
});

test("only one description is open, and its heading stays in place", async ({ page }) => {
  const descriptions = section(page, "Descriptions");
  const heading = (name) => descriptions.getByRole("button", { name: new RegExp(`^${name}`) });
  const open = descriptions.locator('[aria-expanded="true"]');
  await expect(open).toHaveText(/^Abstract/);
  // The abstract above is high now, and closes.
  await page.getByRole("textbox", { name: "Abstract" }).evaluate((text) => (text.style.height = "700px"));
  for (const name of ["Methods", "Abstract"]) {
    await heading(name).scrollIntoViewIfNeeded();
    const top = async () => (await heading(name).boundingBox()).y;
    const before = await top();
    await heading(name).click();
    await expect(open).toHaveText(new RegExp(`^${name}`));
    await expect(descriptions.getByRole("textbox")).toHaveCount(1);
    await expect.poll(async () => Math.abs((await top()) - before)).toBeLessThan(2);
  }
  await heading("Abstract").click();
  await expect(open).toHaveCount(0);
  await expect(heading("Abstract")).toHaveAccessibleName("Abstract Details missing");
});

test("the embargo cannot end before the data exist", async ({ page }) => {
  const embargo = page.getByLabel(/^Embargo until/);
  await field(page, "Date created").fill("2025-06-30");
  await embargo.fill("2025-06-29");
  await embargo.blur();
  await expect(embargo).toHaveAccessibleDescription(/must be after or equal/);
  await embargo.fill("2025-06-30");
  await expect(embargo).not.toHaveAttribute("aria-invalid", "true");
});
