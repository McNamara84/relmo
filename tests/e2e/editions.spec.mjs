import { IGSN, PROXY } from "./addresses.mjs";
import {
  expect,
  expectAccessible,
  expectNoSidewaysScrolling,
  field,
  fillRequired,
  load,
  open,
  reference,
  save,
  section,
  suggestions,
  test,
  texts,
} from "./helpers.mjs";

const VOCABULARIES = "EPOS Multi-Scale Laboratories Keywords";
const sections = (page) => page.locator("main > section").evaluateAll((all) => all.map(({ id }) => id));
const freeKeywords = (page) => section(page, "Free Keywords").locator(".tag");
const DEFAULTS = ["EPOS", "multi-scale laboratories"];

async function submit(page) {
  await page.getByRole("button", { name: "Submit" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("checkbox").check();
  await dialog.getByRole("button", { name: "Submit" }).click();
  await expect(dialog).toContainText("Your metadata has been submitted");
}

test.describe("MSL", () => {
  test.use({ baseURL: `http://${PROXY}/relmo-msl/` });

  const laboratories = (page) => section(page, "Originating Laboratory");
  const chosen = (page) => laboratories(page).getByRole("list").getByRole("listitem");

  test("the form has the sections of ELMO in the same order", async ({ page }) => {
    await open(page);
    await expect(page.locator("#instruments")).toBeVisible();
    expect(await sections(page)).toEqual([
      "resource",
      "authors",
      "contributors",
      "laboratories",
      "descriptions",
      "msl-keywords",
      "thesauri",
      "free-keywords",
      "dates",
      "coverage",
      "instruments",
      "related",
      "funding",
      "rights",
    ]);
    const logo = page.getByRole("link", { name: "EPOS Multi-Scale Laboratories" });
    await expect(logo).toHaveAttribute("href", "https://epos-msl.uu.nl/");
    // ERNIE has a shorter list of resource types for this edition.
    const types = field(page, "Resource Type").locator("option");
    await expect(types).toHaveText(["Choose...", "Dataset", "Software"]);
  });

  test("a laboratory can be found by its domain", async ({ page }) => {
    await open(page);
    const input = field(laboratories(page), "Name of the originating laboratory");
    await input.click();
    await expect(suggestions(page)).toHaveCount(5);
    const groups = page.locator("#laboratory-list").getByRole("group");
    const names = await groups.evaluateAll((all) => all.map((group) => group.getAttribute("aria-label")));
    expect(names).toEqual(["Analogue modelling", "Paleomagnetism", "Rock and melt physics", "Other domains"]);
    await expect(groups.first().getByRole("option")).toHaveText([
      "Analogue Laboratory - University of Bern",
      "HelTec - Helmholtz Laboratory for Tectonic Modelling - GFZ",
    ]);

    await input.fill("paleo");
    await expect(suggestions(page)).toHaveText(["Fort Hoofddijk Laboratory - Utrecht University"]);
    await input.fill("xyzzy");
    await expect(suggestions(page)).toHaveCount(0);
    await input.fill("utrecht");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await suggestions(page).first().click();
    await page.keyboard.press("Escape");
    await expect(chosen(page)).toHaveText([
      "Rock Physics Laboratory - Utrecht University",
      "Fort Hoofddijk Laboratory - Utrecht University",
    ]);
    await chosen(page).last().getByRole("button", { name: "Remove Fort Hoofddijk" }).click();
    await expect(chosen(page)).toHaveCount(1);
    await expect(input).toBeFocused();

    const { text } = await save(page);
    expect(text).toContain('<nameIdentifier nameIdentifierScheme="labid">b2f0</nameIdentifier>');
    expect(text).toContain('affiliationIdentifier="https://ror.org/04pp8hn57"');
  });

  test("laboratories of a file get their current names", async ({ page }) => {
    await open(page);
    const file = reference("laboratories.xml").replaceAll("0f2c1ee1c5e2b9ac5a1f1d6fd1a8b7c0", "9d1c");
    await load(page, file);
    await expect(chosen(page)).toHaveText([
      "HelTec - Helmholtz Laboratory for Tectonic Modelling - GFZ",
      // The list does not contain this one, so it stays as it is.
      "Magnetics labUniversity of Potsdam",
    ]);
  });

  test("the vocabularies are divided into general and specific ones", async ({ page }) => {
    await open(page);
    await page.getByRole("button", { name: `Open Thesaurus: ${VOCABULARIES}` }).click();
    const general = page.getByRole("group", { name: "General Keywords" });
    const specific = page.getByRole("group", { name: "Domain Specific Keywords" });
    await expect(general.getByRole("treeitem")).toHaveCount(5);
    await expect(specific.getByRole("treeitem")).toHaveCount(6);
    // The keyboard does not stop between them.
    await page.getByRole("tree").focus();
    for (let step = 0; step < 5; step += 1) await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Space");
    await expect(specific.getByRole("treeitem").first()).toHaveAttribute("aria-checked", "true");
    await page.getByLabel("Search the vocabulary").fill("breccia");
    await general.getByRole("treeitem", { name: "breccia", exact: true }).first().click();
    await page.getByRole("button", { name: "Done" }).click();
    const tags = section(page, VOCABULARIES).locator(".tag");
    await expect(tags).toHaveText([
      "Analogue modelling of geological processes",
      "Material › sedimentary rock › breccia",
    ]);

    const { text } = await save(page);
    expect(text).toContain('valueURI="https://epos-msl.uu.nl/voc/materials/1.3/sedimentary_rock-breccia"');
  });

  test("keywords keep the version of their vocabulary", async ({ page }) => {
    await open(page);
    await load(page, reference("laboratories.xml").replaceAll("geologicalage/1.3/", "geologicalage/1.1/"));
    await expect(section(page, VOCABULARIES).locator(".tag")).toHaveText(["Geological age › present-day"]);
    await page.getByRole("button", { name: `Open Thesaurus: ${VOCABULARIES}` }).click();
    // Nobody should choose the same concept twice.
    await page.getByLabel("Search the vocabulary").fill("present-day");
    const item = page.getByRole("treeitem", { name: "present-day", exact: true }).first();
    await expect(item).toHaveAttribute("aria-checked", "true");
    await page.getByRole("button", { name: "Done" }).click();
    const { text } = await save(page);
    expect(text).toContain('valueURI="https://epos-msl.uu.nl/voc/geologicalage/1.1/present-day"');
  });

  test("new datasets have the keywords of the catalogue", async ({ page }) => {
    await open(page);
    await expect(freeKeywords(page)).toHaveText(DEFAULTS);
    await freeKeywords(page).first().getByRole("button").click();
    await field(page, "Free Keywords").fill("basalt,");
    await expect(freeKeywords(page)).toHaveText(["multi-scale laboratories", "basalt"]);
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
    await expect(freeKeywords(page)).toHaveText(DEFAULTS);
    // Files stay as they are.
    await load(page, reference("minimal.xml"));
    await expect(freeKeywords(page)).toHaveCount(0);
  });

  test("a draft remembers the laboratories", async ({ page }) => {
    await page.clock.install();
    await open(page);
    // The keywords of a new dataset alone are nothing that anybody would miss.
    await page.clock.runFor(16_000);
    await expect(page.locator("#draft-status")).toContainText("Autosave ready");
    await field(page, "Name of the originating laboratory").click();
    await suggestions(page).first().click();
    await page.clock.runFor(16_000);
    await expect(page.locator("#draft-status")).toContainText("Draft saved at");
    await page.reload();
    await page.getByRole("button", { name: "Restore draft" }).click();
    await expect(chosen(page)).toHaveText(["Analogue Laboratory - University of Bern"]);
    await expect(freeKeywords(page)).toHaveText(DEFAULTS);
  });

  test("a dataset with a laboratory can be submitted", async ({ page }) => {
    await open(page);
    await fillRequired(page, "Data from a laboratory");
    await field(page, "Name of the originating laboratory").click();
    await suggestions(page).first().click();
    await page.keyboard.press("Escape");
    await submit(page);
  });

  test("the guide and the help explain what only this edition has", async ({ page }) => {
    await open(page);
    for (const [name, text] of [
      ["Originating Laboratory", "retrieval of data publications"],
      ["Name of the originating laboratory", "browse the list"],
      [VOCABULARIES, "selectable keywords"],
    ]) {
      await page.getByRole("button", { name: `Help: ${name}`, exact: true }).click();
      await expect(page.getByRole("dialog")).toContainText(text);
      await page.keyboard.press("Escape");
    }
    await page.goto("guide");
    for (const name of ["Originating Laboratory", VOCABULARIES, "Free Keywords"]) {
      await expect(page.getByRole("article").getByRole("heading", { name, exact: true })).toBeVisible();
    }
  });

  for (const theme of ["light", "dark"]) {
    test(`everything follows the rules in ${theme} mode`, async ({ page }) => {
      test.slow();
      await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
      await open(page);
      await load(page, reference("laboratories.xml"));
      await field(page, "Name of the originating laboratory").click();
      await expect(suggestions(page)).toHaveCount(5);
      await expectAccessible(page);
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: `Open Thesaurus: ${VOCABULARIES}` }).click();
      await expect(page.getByRole("treeitem")).toHaveCount(11);
      await expectAccessible(page);
    });
  }

  for (const language of ["en", "de", "fr"]) {
    test.describe(`in the language "${language}"`, () => {
      test.use({ locale: language });

      test("a narrow window needs no sideways scrolling", async ({ page }) => {
        const t = texts(language);
        await page.setViewportSize({ width: 320, height: 640 });
        await open(page);
        await load(page, reference("laboratories.xml"));
        await field(page, t("laboratory.name")).click();
        await expect(suggestions(page)).toHaveCount(5);
        await expectNoSidewaysScrolling(page);
        await page.keyboard.press("Escape");
        await page.locator("#msl-keyword-open").click();
        await expect(page.getByRole("treeitem")).toHaveCount(11);
        await expectNoSidewaysScrolling(page);
      });
    });
  }
});

test.describe("IGSN", () => {
  test.use({ baseURL: `http://${IGSN}/relmo-igsn/` });

  const SHORT = ["resource", "authors", "contributors", "descriptions", "dates", "instruments", "funding", "rights"];

  test("the form is shorter", async ({ page }) => {
    await open(page);
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("RELMO for IGSN");
    await expect(page.locator(".page-subheader")).toContainText("IGSN");
    await expect(page.locator("#instruments")).toBeVisible();
    expect(await sections(page)).toEqual(SHORT);
    await expect(page.getByRole("link", { name: "EPOS" })).toHaveCount(0);

    await page.goto("guide");
    const guide = page.getByRole("article");
    await expect(guide.getByRole("heading", { name: "Funding Reference" })).toBeVisible();
    for (const name of ["Thesauri Keywords", "Free Keywords", "Related Work", "Originating Laboratory"]) {
      await expect(guide.getByRole("heading", { name, exact: true })).toHaveCount(0);
    }
  });

  test("a file shows everything that it contains", async ({ page }) => {
    await open(page);
    await expect(page.locator("#instruments")).toBeVisible();
    await load(page, reference("coverages.xml"));
    await expect(page.locator("#coverage")).toBeVisible();
    expect(await sections(page)).toEqual(SHORT.toSpliced(5, 0, "coverage"));
    await page.getByRole("button", { name: "Help: Spatial and Temporal Coverages" }).click();
    await expect(page.locator("#help .guide")).toHaveText(/\w{3}/);
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
    await expect(page.locator("#coverage")).toHaveCount(0);
  });

  test("a dataset can be submitted", async ({ page }) => {
    await open(page);
    await fillRequired(page, "A sample");
    await submit(page);
  });

  for (const theme of ["light", "dark"]) {
    test(`the form follows the rules in ${theme} mode`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
      await open(page);
      await expect(page.locator("#instruments")).toBeVisible();
      await expectAccessible(page);
    });
  }
});
