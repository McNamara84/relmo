import { GEM } from "./addresses.mjs";
import {
  chosen,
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

test.use({ baseURL: `http://${GEM}/relmo-gem/` });

const HEADER = `Coefficients of a model
begin_of_head ===========================
product_type                gravity_field
modelname                   EIGEN-6C4.gfc
format                          icgem1.0
earth_gravity_constant   0.3986004415E+15
radius                   0.6378136460E+07
max_degree                           2190
errors                             formal
tide_system                     tide_free
end_of_head =============================
gfc    0    0  1.0  0.0  0.0  0.0
`;

const characteristics = (page) => section(page, "Characteristics of the model");
const sources = (page) => section(page, "Data Sources").getByRole("listitem", { name: /^Data source \d+$/ });
/** Data sources can have a name of a model, too. */
const modelName = (page) => field(section(page, "Definition of the model"), "Model name");
const fieldNames = (scope) =>
  scope.locator("label").evaluateAll((all) => all.map((label) => label.firstChild.textContent.trim()));

async function clear(page) {
  await page.getByRole("button", { name: "Clear", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
}

async function readHeader(page, text) {
  await page.getByRole("button", { name: "Fill in metadata fields from model file" }).click();
  const dialog = page.getByRole("dialog", { name: "Upload model file" });
  await dialog.getByLabel("Or paste header text").fill(text);
  await dialog.getByRole("button", { name: "Fill in metadata fields" }).click();
  return dialog;
}

test("the form has the sections of ELMO in the same order", async ({ page }) => {
  await open(page);
  await expect(page.locator(".page-subheader")).toContainText("GEM");
  const thesauri = section(page, "Thesauri Keywords");
  await expect(field(thesauri, "GCMD Platforms")).toBeVisible();
  for (const name of ["ICS Chronostratigraphy", "GEMET"]) {
    await expect(thesauri.getByText(name)).toHaveCount(0);
  }
  expect(await page.locator("main > section").evaluateAll((all) => all.map(({ id }) => id))).toEqual([
    "resource",
    "authors",
    "model",
    "characteristics",
    "sources",
    "contributors",
    "descriptions",
    "thesauri",
    "free-keywords",
    "dates",
    "related",
    "funding",
    "rights",
  ]);
  // Models are always datasets.
  await expect(chosen(field(page, "Resource Type"))).toHaveText("Dataset");
  await expect(section(page, "Descriptions").getByRole("heading", { level: 3 })).toHaveText([
    /^Abstract/,
    "General model description",
    "Input data",
    "Processing procedures",
    "Specific features of resulting gravity field",
    "Other",
  ]);
  // Only one of them is open.
  const texts = section(page, "Descriptions").getByRole("textbox");
  await expect(texts).toHaveAccessibleName("Abstract");
  await page.getByRole("button", { name: "Input data", exact: true }).click();
  await expect(texts).toHaveAccessibleName("Input data");
});

test("the type of the model and its representation decide what is asked", async ({ page }) => {
  await open(page);
  const type = field(page, "Model type");
  await type.selectOption("Static");
  const details = page.locator("#model-details");
  await details.getByLabel("Time-variable coefficients provided").check();
  const description = field(details, "Description of time-variable coefficients");
  await expect(description).toBeFocused();
  await description.fill("Trend and annual signal");

  await type.selectOption("Temporal");
  await field(details, "Release frequency / temporal resolution").selectOption("Other");
  await field(details, "Temporal resolution in days").fill("21");

  await type.selectOption("Topographic");
  await expect(field(details, "Layer approach")).toHaveAttribute("aria-required", "true");
  await details.getByLabel("Provide separate density for crust and mantle").check();
  await expect(field(details, "Mantle: Density information details")).toBeVisible();
  await type.selectOption("Simulated");
  await expect(details).toHaveCount(0);

  await expect(field(characteristics(page), "Radius (in metres)")).toBeVisible();
  await field(page, "Mathematical representation").selectOption("Ellipsoidal harmonics");
  await expect(field(characteristics(page), "Radius (in metres)")).toHaveCount(0);
  await field(characteristics(page), "Errors").selectOption("calibrated");
  expect(await fieldNames(characteristics(page))).toEqual([
    "Tide system",
    "Degree",
    "Errors",
    "Error handling approach",
    "Reference ellipsoid: semimajor axis a",
    "Second variable",
    "Reference ellipsoid: value of the second variable",
    "Earth gravity constant",
  ]);
  await modelName(page).fill("GOCO 06s");
  await page.keyboard.press("Tab");
  await expect(modelName(page)).toHaveAccessibleDescription(/must not contain spaces/);
});

for (const kind of ["static", "temporal", "topographic"]) {
  test(`a file of ELMO about a ${kind} model stays the same`, async ({ page }) => {
    await open(page);
    await load(page, reference(`gravity-${kind}.xml`));
    await expect(modelName(page)).not.toHaveValue("");
    await expect(page.locator("#model-details")).toBeVisible();
    const first = await save(page);
    expect(first.text).toContain("<grav:envelope");
    await clear(page);
    await expect(modelName(page)).toHaveValue("");
    await load(page, first.text);
    expect((await save(page)).text).toEqual(first.text);
  });
}

test("the header of a model file fills in the characteristics", async ({ page }) => {
  await open(page);
  const dialog = await readHeader(page, "nothing useful");
  await expect(dialog.getByRole("alert")).toContainText("There is nothing in this text");
  await dialog
    .locator("#model-file-input")
    .setInputFiles({ name: "EIGEN-6C4.gfc", mimeType: "text/plain", buffer: Buffer.from(HEADER) });
  await dialog.getByRole("button", { name: "Fill in metadata fields" }).click();
  await expect(dialog).toBeHidden();
  await expect(field(page, "Degree")).toHaveValue("2190");
  await expect(chosen(field(page, "Tide system"))).toHaveText("Tide-free");
  await expect(chosen(field(page, "Errors"))).toHaveText("formal");
  await expect(field(page, "Radius (in metres)")).toHaveValue("0.6378136460E+07");
  await expect(field(page, "Earth gravity constant")).toHaveValue("0.3986004415E+15");
  await expect(modelName(page)).toHaveValue("EIGEN-6C4");
  await expect(chosen(field(page, "File format"))).toHaveText("icgem1.0");
  // What the text does not mention stays as it is.
  await expect(await readHeader(page, "max_degree 60")).toBeHidden();
  await expect(field(page, "Degree")).toHaveValue("60");
  await expect(chosen(field(page, "Errors"))).toHaveText("formal");
});

test("pasted text corrects the chosen file, and a radius that is not needed is named", async ({ page }) => {
  await open(page);
  await field(page, "Mathematical representation").selectOption("Ellipsoidal harmonics");
  await page.locator("#model-file-open").click();
  const dialog = page.getByRole("dialog", { name: "Upload model file" });
  await dialog
    .locator("#model-file-input")
    .setInputFiles({ name: "EIGEN-6C4.gfc", mimeType: "text/plain", buffer: Buffer.from(HEADER) });
  await dialog.getByLabel("Or paste header text").fill("max_degree 60");
  await dialog.getByRole("button", { name: "Fill in metadata fields" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText(/^The fields were filled in.*The radius was not taken over/)).toBeVisible();
  await expect(field(page, "Degree")).toHaveValue("60");
  await expect(chosen(field(page, "Tide system"))).toHaveText("Tide-free");
});

test("numbers that no model can have are marked", async ({ page }) => {
  await open(page);
  const check = async (input, value, message) => {
    await input.fill(value);
    await page.keyboard.press("Tab");
    await expect(input).toHaveAccessibleDescription(message);
  };
  await check(field(page, "Radius (in metres)"), "0", /positive number/);
  await check(field(page, "Earth gravity constant"), "0.0E+15", /positive number/);
  await field(page, "Mathematical representation").selectOption("Ellipsoidal harmonics");
  await field(page, "Reference ellipsoid: semimajor axis a").fill("6378137.0");
  const value = field(page, "Reference ellipsoid: value of the second variable");
  // Without knowing what it is, the file has no place for it.
  await expect(value).not.toBeEditable();
  const variable = field(page, "Second variable");
  await variable.selectOption({ index: 1 });
  await check(value, "6378138", /cannot be longer/);
  await variable.selectOption({ index: 2 });
  await check(value, "298.25", /from 0 to less than 1/);
  await variable.selectOption({ index: 3 });
  await expect(value).not.toHaveAccessibleDescription(/reciprocal flattening as a number/);
  await check(value, "0.0033", /reciprocal flattening as a number greater than 1/);
  // What gets lost must not look as if it were still there.
  await variable.selectOption({ index: 0 });
  await expect(value).toHaveValue("");
  await expect(value).not.toBeEditable();
});

test("data sources ask for what belongs to their type", async ({ page }) => {
  await open(page);
  const add = page.getByRole("button", { name: "Add data source" });
  const last = sources(page).last();
  await add.click();
  // Only topographic models are calculated from the terrain.
  const types = ["Satellite", "Ground data", "Altimetry", "Reference Model"];
  await expect(field(last, "Type").locator("option")).toHaveText(types);
  await field(last, "Satellites").fill("balloons");
  await suggestions(page).first().click();
  await expect(keywords(last, "Platforms › Air-based Platforms")).toHaveText(["BALLOONS"]);
  // The keywords of the dataset are a list of their own.
  await expect(section(page, "Thesauri Keywords").locator(".tag")).toHaveCount(0);

  await add.click();
  await expect(field(last, "Type")).toBeFocused();
  await field(last, "Type").selectOption("Reference Model");
  await field(last, "Details").selectOption("Global Gravitational Model");
  await field(last, "Model name").fill("GOCO06s");
  await field(last, "Identifier").fill("10.5880/ICGEM.2019.002");
  await expect(chosen(field(last, "Identifier type"))).toHaveText("DOI");
  await field(page, "Model type").selectOption("Topographic");
  await add.click();
  // The way back to the heading is long now.
  await expect(add).toHaveCount(2);
  await field(last, "Type").selectOption("Elevation/Terrain");
  await field(last, "Details").selectOption("Isostasy");
  await field(last, "Compensation depth (in meters)").fill("30000");

  const { text } = await save(page);
  for (const part of ["BALLOONS", "<grav:name>GOCO06s", "Isostasy", "30000"]) expect(text).toContain(part);
  await page.getByRole("button", { name: "Remove data source 1" }).click();
  await expect(sources(page)).toHaveCount(2);
  await expect(add).toBeFocused();

  // Nothing changes on its own, but the source does not fit any more.
  await field(page, "Model type").selectOption("Static");
  await expect(field(last, "Type")).toHaveAccessibleDescription(/^Only topographic models/);
  await field(last, "Type").selectOption("Satellite");
  await field(last, "Description").fill("All satellites");
  await page.locator("#action-submit").click();
  const list = page.getByRole("dialog", { name: "Submission not possible" });
  await list.getByRole("button", { name: "Satellites" }).click();
  await expect(field(last, "Satellites")).toBeFocused();
  await expect(field(last, "Satellites")).toHaveAccessibleDescription(/at least one satellite/);
});

test("a published model becomes a new dataset", async ({ page }) => {
  const attributes = {
    titles: [{ title: "EIGEN-6C4: A combined gravity field model" }],
    types: { resourceTypeGeneral: "Model" },
    formats: ["icgem1.0"],
  };
  await page.route("**/api/v2/doi/lookup/**", (route) =>
    route.fulfill({ json: { found: true, doi: "10.5880/icgem.2015.1", attributes } }),
  );
  await open(page);
  await page.getByLabel(/^Re-use metadata/).fill("10.5880/icgem.2015.1");
  await page.getByRole("button", { name: "Import metadata from an existing DOI" }).click();
  const dialog = page.getByRole("dialog", { name: "Pre-fill from DOI" });
  await expect(dialog.locator("#changed").getByRole("listitem")).toHaveText([/always datasets\): Model → Dataset$/]);
  await expect(dialog.locator("#left-out")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Apply" }).click();
  await expect(chosen(field(page, "Resource Type"))).toHaveText("Dataset");
  await expect(chosen(field(page, "File format"))).toHaveText("icgem1.0");
});

test("the name of the model comes in front of the title, and only in files", async ({ page }) => {
  await open(page);
  const title = field(page, "Title");
  await title.fill("A combined gravity field model");
  await modelName(page).fill("EIGEN-6C4");
  await expect(title).toHaveAccessibleDescription(/EIGEN-6C4: A combined gravity field model$/);
  const { text } = await save(page);
  expect(text).toContain("EIGEN-6C4: A combined gravity field model<");
  await load(page, text);
  await expect(title).toHaveValue("A combined gravity field model");

  await page.getByRole("button", { name: "Save as JSON-LD" }).click();
  await expect(page.getByRole("dialog")).toContainText("only in the XML file");
});

test("a complete model can be submitted, and nothing else", async ({ page }) => {
  await open(page);
  await page.locator("#action-submit").click();
  const list = page.getByRole("dialog", { name: "Submission not possible" });
  for (const name of ["Model type", "File format", "Model name", "Tide system", "Radius", "Earth gravity constant"]) {
    await expect(list.getByRole("button", { name })).toBeVisible();
  }
  await list.getByRole("button", { name: "Model type" }).click();
  await expect(field(page, "Model type")).toBeFocused();

  await fillRequired(page, "A model of the gravity field");
  await field(page, "Model type").selectOption("Static");
  await field(page, "Mathematical representation").selectOption("Spherical harmonics");
  await field(page, "File format").selectOption("icgem1.0");
  await modelName(page).fill("EIGEN-6C4");
  await readHeader(page, HEADER);
  await page.locator("#action-submit").click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("checkbox").first().check();
  await dialog.getByRole("button", { name: "Submit" }).click();
  await expect(dialog).toContainText("Your metadata has been submitted");
});

test("nothing is saved before somebody has changed something", async ({ page }) => {
  await page.clock.install();
  await open(page);
  await expect(chosen(field(page, "License"))).toContainText("CC-BY-4.0");
  await page.clock.runFor(16_000);
  const status = page.locator("#draft-status");
  await expect(status).toContainText("Autosave ready");
  await field(page, "Title").fill("A model");
  await page.clock.runFor(16_000);
  await expect(status).toContainText("Draft saved at");
  await clear(page);
  await page.clock.runFor(16_000);
  await page.reload();
  await expect(page.locator("#authors")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("clearing the form and a draft include the model", async ({ page }) => {
  await page.clock.install();
  await open(page);
  await load(page, reference("gravity-topographic.xml"));
  const count = await sources(page).count();
  const name = await modelName(page).inputValue();
  await page.clock.runFor(16_000);
  await expect(page.locator("#draft-status")).toContainText("Draft saved at");
  await page.reload();
  await page.getByRole("button", { name: "Restore draft" }).click();
  await expect(modelName(page)).toHaveValue(name);
  await expect(sources(page)).toHaveCount(count);

  await clear(page);
  await expect(modelName(page)).toHaveValue("");
  await expect(sources(page)).toHaveCount(0);
  await expect(chosen(field(page, "Resource Type"))).toHaveText("Dataset");
});

test("the guide and the help explain what only this edition has", async ({ page }) => {
  await open(page);
  for (const [name, text] of [
    ["Definition of the model", "Global Gravitational Models"],
    ["Data Sources", "one or many data sources"],
    ["Input data", "Specific features of resulting gravity field"],
    ["Earth gravity constant", "times the mass of the Earth"],
  ]) {
    await page.getByRole("button", { name: `Help: ${name}`, exact: true }).click();
    await expect(page.getByRole("dialog")).toContainText(text);
    await page.keyboard.press("Escape");
  }
  await page.goto("guide");
  const guide = page.getByRole("article");
  await expect(guide.getByRole("heading", { name: "Tide system" })).toBeVisible();
  await expect(guide).not.toContainText("attach a data description");
  const elsewhere = ["GEMET Concepts", "Spatial and Temporal coverage", "Used Instruments", "Product Type"];
  for (const name of ["Technical Information", ...elsewhere]) {
    await expect(guide.getByRole("heading", { name })).toHaveCount(0);
  }
});

for (const theme of ["light", "dark"]) {
  test(`everything follows the rules in ${theme} mode`, async ({ page }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await open(page);
    await load(page, reference("gravity-topographic.xml"));
    await modelName(page).fill("with spaces");
    await expectAccessible(page);
    await page.locator("#model-file-open").click();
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
      for (const kind of ["temporal", "topographic"]) {
        await load(page, reference(`gravity-${kind}.xml`));
        await expect(section(page, t(`relmo.gravity.${kind}`))).toBeVisible();
        await expectNoSidewaysScrolling(page);
      }
      await page.locator("#model-file-open").click();
      await expectNoSidewaysScrolling(page);
    });
  });
}
