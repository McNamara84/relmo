import {
  action,
  addPerson,
  addPersons,
  expect,
  expectAccessible,
  expectNoSidewaysScrolling,
  field,
  fillRequired,
  load,
  open,
  reference,
  test,
  texts,
} from "./helpers.mjs";

/** Opens every card and enters something wrong, so that all fields and messages are visible. */
async function fillForm(page, t = texts("en")) {
  await addPerson(page, "Alpha", t);
  const authors = page.locator("#authors");
  await authors.getByRole("button", { name: t("authors.addPerson") }).click();
  await authors.getByLabel(t("authors.contactPersonLabel")).check();
  await authors.getByLabel(t("contactPersons.email")).fill("wrong");
  await field(authors, t("authors.affiliations")).fill("GFZ");
  await page.locator("#contributors").getByRole("button", { name: t("contributors.addPerson") }).click();
  for (const list of ["related", "coverage", "funding"]) await page.locator(`#${list}-add`).click();
  await page.locator("#title-add").click();
  await page.locator("#free-keyword").fill("seismology, a longer keyword that needs a lot of space,");
  await field(page, t("relmo.map.latMin")).fill("91");
  await field(page, t("coverage.description")).focus();
}

const dialogs = [
  ["help", (page) => page.getByRole("button", { name: "Help: Resource Type" }).click(), "Data encoded"],
  ["thesaurus", (page) => page.getByRole("button", { name: "Open Thesaurus" }).first().click(), "EARTH SCIENCE"],
  ["map", (page) => page.getByRole("button", { name: "Choose on the map" }).first().click(), "Nothing chosen yet"],
  ["ORCID search", (page) => page.getByRole("button", { name: "Search ORCID" }).first().click(), "First Name"],
  ["CSV upload", (page) => page.getByRole("button", { name: "Upload CSV File" }).click(), "example"],
  ["clearing", (page) => action(page, "clear"), "?"],
  ["loading", (page) => action(page, "load"), "Drop the file here"],
  ["saving", (page) => page.getByRole("button", { name: "Save as XML" }).click(), "Filename"],
  ["feedback", (page) => action(page, "feedback"), "Which functions"],
  ["missing fields", (page) => page.getByRole("button", { name: "Submit" }).click(), "Abstract"],
  ["changelog", (page) => page.getByRole("button", { name: /^Changelog/ }).click(), "RELMO"],
];

for (const theme of ["light", "dark"]) {
  test.describe(`in ${theme} mode`, () => {
    test.beforeEach(({ page }) => page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" }));

    test("the form follows the rules", async ({ page }) => {
      test.slow();
      await open(page);
      await expectAccessible(page);
      await fillForm(page);
      await expectAccessible(page);
    });

    test("a complete dataset follows the rules", async ({ page }) => {
      test.slow();
      await open(page);
      await load(page, reference("full.xml"));
      await expectAccessible(page);
      // Closed cards look different from open ones.
      for (const button of await page.getByRole("button", { name: /^Edit (author|contributor|related work) entry/ }).all()) {
        await button.click();
      }
      await expectAccessible(page);
    });

    test("the dialogs follow the rules", async ({ page }) => {
      test.slow();
      await open(page);
      await page.locator("#authors").getByRole("button", { name: "Add person" }).click();
      await page.locator("#coverage-add").click();
      for (const [name, click, content] of dialogs) {
        await test.step(name, async () => {
          await click(page);
          await expect(page.getByRole("dialog")).toContainText(content);
          await expectAccessible(page);
          await page.keyboard.press("Escape");
          await expect(page.getByRole("dialog")).toBeHidden();
        });
      }
    });

    test("submitting follows the rules", async ({ page }) => {
      await open(page);
      await fillRequired(page);
      await page.getByRole("button", { name: "Submit" }).click();
      const dialog = page.getByRole("dialog");
      await dialog.getByLabel("URL to data").fill("no address");
      await dialog.getByRole("checkbox").check();
      page.allowProblems();
      await dialog.getByRole("button", { name: "Submit" }).click();
      await expect(dialog.locator('[aria-invalid="true"]')).toBeVisible();
      await expectAccessible(page);
      await dialog.getByLabel("URL to data").fill("");
      await dialog.getByRole("button", { name: "Submit" }).click();
      await expect(dialog).toContainText("Your metadata has been submitted");
      await expectAccessible(page);
    });

    for (const view of ["guide", "privacy"]) {
      test(`the page "${view}" follows the rules`, async ({ page }) => {
        await page.goto(view);
        await expect(page.locator("#guide h2").first()).toBeVisible();
        await expectAccessible(page);
      });
    }
  });
}

// The texts differ in length, so every language has to fit.
for (const language of ["en", "de", "fr"]) {
  test.describe(`in the language "${language}"`, () => {
    test.use({ locale: language });

    test("a narrow window needs no sideways scrolling", async ({ page }) => {
      test.slow();
      const t = texts(language);
      await page.setViewportSize({ width: 320, height: 640 });
      await open(page);
      await expect(page.locator("html")).toHaveAttribute("lang", language);
      await fillForm(page, t);
      await expectNoSidewaysScrolling(page);
      for (const menu of ["#overview", "#action-more", ".menu-toggle"]) {
        await page.locator(menu).click();
        await expectNoSidewaysScrolling(page);
        await page.keyboard.press("Escape");
      }

      // Nothing can be saved as long as this text is neither accepted nor removed.
      await page.locator("#author-1-affiliation").fill("");
      const click = (id) => () => page.locator(id).click();
      const steps = [
        [click("#thesaurus-science-open"), "#tree"],
        [click("#coverage-0-map"), "#map-canvas"],
        [() => action(page, "load"), "#load"],
        [() => action(page, "save-xml"), "#save"],
        [() => action(page, "submit"), "#incomplete"],
        [() => action(page, "feedback"), "#feedback"],
        [click("#changelog-open"), "#changelog .release"],
      ];
      for (const [show, content] of steps) {
        await show();
        await expect(page.locator(content).first()).toBeVisible();
        await expectNoSidewaysScrolling(page);
        await page.keyboard.press("Escape");
        await expect(page.getByRole("dialog")).toBeHidden();
      }
    });

    test("fields next to each other stay in line", async ({ page }) => {
      await open(page);
      for (const list of ["coverage", "funding"]) await page.locator(`#${list}-add`).click();
      await page.locator("#version").fill("wrong");
      await page.locator("#year").fill("26");
      await page.locator("#year").blur();
      for (const width of [375, 800, 1100, 1440]) {
        await page.setViewportSize({ width, height: 900 });
        const rows = await page.evaluate(() => {
          const rows = {};
          for (const field of document.querySelectorAll(".fields > .field")) {
            const input = field.querySelector("input, select, textarea");
            const list = (rows[Math.round(field.getBoundingClientRect().top)] ??= []);
            list.push(input.getBoundingClientRect().top);
          }
          return Object.values(rows);
        });
        expect(rows.some((inputs) => inputs.length > 1)).toBe(true);
        for (const inputs of rows) {
          expect(Math.max(...inputs) - Math.min(...inputs), `${width} px: ${inputs}`).toBeLessThan(1);
        }
      }
    });

    test("the guide needs no sideways scrolling", async ({ page }) => {
      await page.setViewportSize({ width: 320, height: 640 });
      await page.goto("guide");
      await expect(page.locator("#guide h2").first()).toBeVisible();
      await page.locator("#guide-search").fill("ORCID");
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
