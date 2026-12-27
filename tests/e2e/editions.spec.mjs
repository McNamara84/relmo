import { PROXY } from "./addresses.mjs";
import {
  expect,
  expectAccessible,
  expectNoSidewaysScrolling,
  field,
  fillRequired,
  keywords,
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
/** The numbers of two laboratories that ERNIE does not know, in the file `laboratories.xml`. */
const HIGH_PRESSURE = "0f2c1ee1c5e2b9ac5a1f1d6fd1a8b7c0";
const MAGNETICS = "9b1e6d5d2f6b4c0e8a3f7c2d1e0f9a8b";
const UNKNOWN = "This laboratory is not in the current list.";

/** Loads a file with laboratories that somebody has to check. */
async function loadWithDoubts(page, text, ...doubts) {
  await page.locator("#action-load").click();
  await page.locator("#load-file").setInputFiles({
    name: "dataset.xml",
    mimeType: "text/plain",
    buffer: Buffer.from(text),
  });
  const dialog = page.getByRole("dialog");
  await expect(dialog.locator("#to-check").getByRole("listitem")).toHaveText(doubts);
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toBeHidden();
}

const loadLaboratories = (page, change = (file) => file) =>
  loadWithDoubts(page, change(reference("laboratories.xml")), /^High-pressure lab/, /^Magnetics lab/);

async function submit(page) {
  await page.getByRole("button", { name: "Submit" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("checkbox").check();
  await dialog.getByRole("button", { name: "Submit" }).click();
  await expect(dialog).toContainText("Your metadata has been submitted");
}

test.describe("MSL", () => {
  test.use({ baseURL: `http://${PROXY}/relmo-msl/` });

  const laboratories = (page) => section(page, "Originating Laboratories");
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

  test("a laboratory can be found by its domain and country", async ({ page }) => {
    await open(page);
    const input = field(laboratories(page), "Name of the originating laboratory");
    await input.click();
    await expect(suggestions(page)).toHaveCount(5);
    await expect(page.locator("#laboratory-list")).toHaveAttribute("aria-multiselectable", "true");
    const groups = page.locator("#laboratory-list").getByRole("group");
    const names = await groups.evaluateAll((all) => all.map((group) => group.getAttribute("aria-label")));
    expect(names).toEqual(["Analogue modelling", "Paleomagnetism", "Rock and melt physics", "Other domains"]);
    await expect(groups.first().getByRole("option")).toHaveText([
      "Analogue LaboratoryUniversity of Bern, Switzerland",
      "HelTec - Helmholtz Laboratory for Tectonic ModellingGFZ, Germany",
    ]);

    await input.fill("paleo");
    await expect(suggestions(page)).toHaveText(["Fort Hoofddijk LaboratoryUtrecht University, Netherlands"]);
    await input.fill("germany");
    await expect(suggestions(page)).toHaveText([/^HelTec/]);
    await input.fill("xyzzy");
    await expect(suggestions(page)).toHaveCount(0);
    await input.fill("utrecht");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await suggestions(page).first().click();
    await page.keyboard.press("Escape");
    await expect(chosen(page)).toHaveText([
      "Rock Physics LaboratoryUtrecht University",
      "Fort Hoofddijk LaboratoryUtrecht University",
    ]);
    await chosen(page).last().getByRole("button", { name: "Remove Fort Hoofddijk" }).click();
    await expect(chosen(page)).toHaveCount(1);
    await expect(input).toBeFocused();

    const { text } = await save(page);
    expect(text).toContain('<nameIdentifier nameIdentifierScheme="labid">b2f0</nameIdentifier>');
    expect(text).toContain('affiliationIdentifier="https://ror.org/04pp8hn57"');
  });

  test("laboratories of a file get their current details", async ({ page }) => {
    await open(page);
    // ELMO writes the affiliation into the name.
    const file = reference("laboratories.xml")
      .replace(HIGH_PRESSURE, "9d1c")
      .replace("High-pressure lab", "HelTec - Helmholtz laboratory for tectonic modelling - GFZ")
      .replace(MAGNETICS, "77aa")
      .replace("Magnetics lab", "Laboratory without details");
    await load(page, file);
    await expect(chosen(page)).toHaveText([
      "HelTec - Helmholtz Laboratory for Tectonic ModellingGFZ",
      // What the list does not know stays as it is in the file.
      "Laboratory without detailsUniversity of Potsdam",
    ]);
    const { text } = await save(page);
    expect(text).toContain(
      '<contributorName nameType="Organizational">HelTec - Helmholtz Laboratory for Tectonic Modelling</contributorName>',
    );
    expect(text).toContain('affiliationIdentifier="https://ror.org/03bnmw459"');
  });

  test("a wrong or unknown laboratory in a file does not go unnoticed", async ({ page }) => {
    await open(page);
    const file = reference("laboratories.xml").replace(HIGH_PRESSURE, "9d1c");
    const other = /number of this laboratory belongs to “HelTec - Helmholtz Laboratory for Tectonic Modelling - GFZ”/;
    await loadWithDoubts(page, file, other, /^Magnetics lab.*is not in the current list/);
    await expect(chosen(page)).toHaveText([other, new RegExp(UNKNOWN)]);
    await expect(chosen(page).first()).toContainText("High-pressure lab");
    await expectAccessible(page);
    // Nothing changes as long as nobody has decided.
    expect((await save(page)).text).toContain('<contributorName nameType="Organizational">High-pressure lab<');

    await chosen(page).first().getByRole("button", { name: /^Take over “HelTec/ }).click();
    await expect(chosen(page).first()).toHaveText("HelTec - Helmholtz Laboratory for Tectonic ModellingGFZ");
    await expect(chosen(page).first().getByRole("button")).toBeFocused();
    expect((await save(page)).text).not.toContain("High-pressure lab");
  });

  test("the list replaces a laboratory that has its number by mistake", async ({ page }) => {
    await open(page);
    const file = reference("laboratories.xml").replace(HIGH_PRESSURE, "9d1c");
    await loadWithDoubts(page, file, /^High-pressure lab/, /^Magnetics lab/);
    await field(laboratories(page), "Name of the originating laboratory").fill("heltec");
    await expect(suggestions(page)).toHaveAttribute("aria-selected", "false");
    await suggestions(page).click();
    await expect(suggestions(page)).toHaveAttribute("aria-selected", "true");
    await expect(chosen(page).first()).toHaveText("HelTec - Helmholtz Laboratory for Tectonic ModellingGFZ");
    await expect(chosen(page)).toHaveCount(2);
  });

  test("a laboratory that is not in the list does not get lost", async ({ page }) => {
    await open(page);
    await fillRequired(page, "Data from an unknown laboratory");
    const input = field(laboratories(page), "Name of the originating laboratory");
    await input.fill("My own laboratory");
    await expect(input).not.toHaveAttribute("aria-invalid", "true");
    await page.keyboard.press("Tab");
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await expect(input).toHaveAccessibleDescription(/“My own laboratory” is not part of the dataset.*Hosting Institution/);
    for (const button of ["Submit", "Save as XML"]) {
      await page.getByRole("button", { name: button }).click();
      await expect(page.getByRole("dialog")).toBeHidden();
      await expect(input).toBeFocused();
      await page.locator("#action-load").focus();
    }
    await input.fill("");
    await expect(input).not.toHaveAttribute("aria-invalid", "true");
    await submit(page);
  });

  test("text for a keyword that does not exist does not get lost", async ({ page }) => {
    await open(page);
    const input = field(page, VOCABULARIES);
    await input.fill("no such keyword");
    await page.keyboard.press("Tab");
    await expect(input).toHaveAccessibleDescription(/“no such keyword” is not part of the dataset/);
    await page.getByRole("button", { name: "Save as XML" }).click();
    await expect(input).toBeFocused();
    await input.fill("breccia");
    await suggestions(page).first().click();
    await expect(keywords(section(page, VOCABULARIES), "Material › sedimentary rock")).toHaveText(["breccia"]);
    await save(page);
  });

  test("the metadata of a published dataset become those of a new one", async ({ page }) => {
    const subject = (name, address, vocabulary) => ({
      subject: name,
      subjectScheme: "EPOS MSL vocabulary",
      schemeUri: `https://epos-msl.uu.nl/voc/${vocabulary}/1.3/`,
      valueUri: `https://epos-msl.uu.nl/voc/${vocabulary}/1.3/${address}`,
    });
    const laboratory = (name, number) => ({
      name,
      nameType: "Organizational",
      contributorType: "HostingInstitution",
      affiliation: [{ name: "Italy" }],
      nameIdentifiers: [{ nameIdentifier: number, nameIdentifierScheme: "labid" }],
    });
    const cohesion = "measured_property-friction_-_controlled_slip_rate-cohesion";
    await page.route("**/api/v2/doi/lookup/**", (route) =>
      route.fulfill({
        json: {
          found: true,
          doi: "10.5880/fidgeo.2024.048",
          attributes: {
            titles: [{ title: "Rocks and more" }],
            subjects: [{ subject: "basalt" }, subject("cohesion", cohesion, "rockphysics")],
            contributors: [laboratory("Tectonics Modelling Laboratory", "0c5e")],
          },
        },
      }),
    );
    await open(page);
    const source = page.getByLabel(/^Re-use metadata/);
    await source.fill("10.5880/fidgeo.2024.048");
    await page.getByRole("button", { name: "Import metadata from an existing DOI" }).click();
    const dialog = page.getByRole("dialog", { name: "Pre-fill from DOI" });
    await expect(dialog.locator("#to-check").getByRole("listitem")).toHaveText([
      /^Tectonics Modelling Laboratory.*belongs to “Fort Hoofddijk Laboratory - Utrecht University”/,
    ]);
    await dialog.getByRole("button", { name: "Apply" }).click();

    await expect(chosen(page)).toHaveText(/^Tectonics Modelling LaboratoryItaly/);
    const path = "Rock and melt physics › Measured property › friction - controlled slip rate";
    await expect(keywords(section(page, VOCABULARIES), path)).toHaveText(["cohesion"]);
    await expect(freeKeywords(page)).toHaveText(["basalt", ...DEFAULTS]);
    // The field stays filled, so everybody can see where the metadata come from.
    await expect(source).toHaveValue("10.5880/fidgeo.2024.048");
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
    await expect(source).toHaveValue("");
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
    // The name of a vocabulary is no keyword, but what it contains is.
    const vocabulary = specific.getByRole("treeitem").first();
    await page.keyboard.press("Space");
    await expect(vocabulary).toHaveAttribute("aria-expanded", "true");
    await expect(vocabulary).not.toHaveAttribute("aria-checked");
    await expect(vocabulary.locator(".tree-box")).toHaveCount(0);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Space");
    await expect(specific.getByRole("treeitem").nth(1)).toHaveAttribute("aria-checked", "true");
    await page.getByLabel("Search the vocabulary").fill("breccia");
    await general.getByRole("treeitem", { name: "breccia", exact: true }).first().click();
    await page.getByRole("button", { name: "Done" }).click();
    const vocabularies = section(page, VOCABULARIES);
    await expect(keywords(vocabularies, "Analogue modelling of geological processes")).toHaveText(["Modeled structure"]);
    await expect(keywords(vocabularies, "Material › sedimentary rock")).toHaveText(["breccia"]);

    const { text } = await save(page);
    expect(text).toContain('valueURI="https://epos-msl.uu.nl/voc/materials/1.4/sedimentary_rock-breccia"');
  });

  test("keywords keep the version of their vocabulary", async ({ page }) => {
    await open(page);
    await loadLaboratories(page, (file) => file.replaceAll("geologicalage/1.3/", "geologicalage/1.1/"));
    const tags = keywords(section(page, VOCABULARIES), "Geological age");
    await expect(tags).toHaveText(["present-day"]);
    await page.getByRole("button", { name: `Open Thesaurus: ${VOCABULARIES}` }).click();
    // Nobody should choose the same concept twice.
    await page.getByLabel("Search the vocabulary").fill("present-day");
    const item = page.getByRole("treeitem", { name: "present-day", exact: true }).first();
    await expect(item).toHaveAttribute("aria-checked", "true");
    await page.getByRole("button", { name: "Done" }).click();
    const { text } = await save(page);
    expect(text).toContain('valueURI="https://epos-msl.uu.nl/voc/geologicalage/1.1/present-day"');
  });

  test("a concept without its path is the one that its address names", async ({ page }) => {
    await open(page);
    await loadLaboratories(page, (file) =>
      file
        .replaceAll("geologicalage/1.3/", "geologicalage/1.1/")
        .replace("Geological age &gt; present-day", "present-day"),
    );
    const tags = keywords(section(page, VOCABULARIES), "Geological age");
    await expect(tags).toHaveText(["present-day"]);
    await field(page, VOCABULARIES).fill("present-day");
    const suggestion = suggestions(page).filter({ hasText: /^Geological age › present-day$/ });
    await expect(suggestion).toHaveAttribute("aria-selected", "true");
    await suggestion.click();
    await expect(tags).toHaveCount(0);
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
    await expect(chosen(page)).toHaveText(["Analogue LaboratoryUniversity of Bern"]);
    await expect(freeKeywords(page)).toHaveText(DEFAULTS);
  });

  test("the draft of another edition stays", async ({ page }) => {
    await open(page);
    await page.evaluate(() => localStorage.setItem("relmo.draft", "of the standard edition"));
    const looked = page.waitForResponse("**/api/v2/drafts/**");
    await page.reload();
    await looked;
    await expect(page.locator("#draft-status")).toContainText("Autosave ready");
    expect(await page.evaluate(() => localStorage.getItem("relmo.draft"))).toBe("of the standard edition");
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
      ["Originating Laboratories", "retrieval of data publications"],
      ["Name of the originating laboratory", "browse the list"],
      [VOCABULARIES, "selectable keywords"],
    ]) {
      await page.getByRole("button", { name: `Help: ${name}`, exact: true }).click();
      await expect(page.getByRole("dialog")).toContainText(text);
      await page.keyboard.press("Escape");
    }
    await page.goto("guide");
    for (const name of ["Originating Laboratories", VOCABULARIES, "Free Keywords"]) {
      await expect(page.getByRole("article").getByRole("heading", { name, exact: true })).toBeVisible();
    }
  });

  for (const theme of ["light", "dark"]) {
    test(`everything follows the rules in ${theme} mode`, async ({ page }) => {
      test.slow();
      await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
      await open(page);
      await loadLaboratories(page);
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
        await loadLaboratories(page);
        await expect(page.locator("#laboratory-0-error")).toHaveText(t("relmo.laboratories.unknown"));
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

test("the standard edition shows everything that a file for MSL contains", async ({ page }) => {
  const STANDARD = [
    "resource",
    "authors",
    "contributors",
    "descriptions",
    "thesauri",
    "free-keywords",
    "dates",
    "coverage",
    "instruments",
    "related",
    "funding",
    "rights",
  ];
  await open(page);
  await expect(page.locator("#instruments")).toBeVisible();
  expect(await sections(page)).toEqual(STANDARD);
  await expect(page.getByRole("link", { name: "EPOS" })).toHaveCount(0);

  // This edition only asks for the list of laboratories when it needs it.
  await loadLaboratories(page);
  await expect(page.locator("#laboratories").getByText(UNKNOWN)).toHaveCount(2);
  expect(await sections(page)).toEqual(
    STANDARD.toSpliced(3, 1, "laboratories", "descriptions", "msl-keywords"),
  );
  await page.getByRole("button", { name: "Help: Originating Laboratories" }).click();
  await expect(page.locator("#help .guide")).toHaveText(/\w{3}/);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Clear", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
  await expect(page.locator("#laboratories")).toHaveCount(0);
  expect(await sections(page)).toEqual(STANDARD);

  await page.goto("guide");
  const guide = page.getByRole("article");
  await expect(guide.getByRole("heading", { name: "Funding Reference" })).toBeVisible();
  await expect(guide.getByRole("heading", { name: "Originating Laboratories" })).toHaveCount(0);
});

test("the first DOI in the standard edition already says what is wrong with its laboratory", async ({ page }) => {
  const nameIdentifiers = [{ nameIdentifier: "0c5e", nameIdentifierScheme: "labid" }];
  const laboratory = { nameType: "Organizational", contributorType: "HostingInstitution", nameIdentifiers };
  const contributors = [{ name: "Tectonics Modelling Laboratory", ...laboratory }];
  await page.route("**/api/v2/doi/lookup/**", (route) =>
    route.fulfill({ json: { found: true, doi: "10.5880/fidgeo.2024.048", attributes: { contributors } } }),
  );
  await open(page);
  await page.getByLabel(/^Re-use metadata/).fill("10.5880/fidgeo.2024.048");
  await page.getByRole("button", { name: "Import metadata from an existing DOI" }).click();
  const dialog = page.getByRole("dialog", { name: "Pre-fill from DOI" });
  await expect(dialog.locator("#to-check").getByRole("listitem")).toHaveText([/belongs to “Fort Hoofddijk Laboratory/]);
});
