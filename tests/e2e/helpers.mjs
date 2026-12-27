import { readFileSync } from "node:fs";

import { AxeBuilder } from "@axe-core/playwright";
import { test as base, expect } from "@playwright/test";

const stub = readFileSync(new URL("google-maps-stub.js", import.meta.url), "utf8");
const API = "https://maps.googleapis.com/**";

const ORGANISATIONS = [
  { id: "https://ror.org/04z8jg394", name: "GFZ Helmholtz Centre for Geosciences", other: [] },
  { id: "https://ror.org/03bnmw459", name: "University of Potsdam", other: [] },
];

const FUNDERS = [
  { crossRefId: "501100001659", name: "Deutsche Forschungsgemeinschaft" },
  { crossRefId: "501100000780", name: "European Commission" },
  { crossRefId: "100000001", name: "National Science Foundation" },
];

const employment = (name, ror, end = null) => ({
  summaries: [
    {
      "employment-summary": {
        "end-date": end && { year: { value: end } },
        organization: {
          name,
          "disambiguated-organization": {
            "disambiguated-organization-identifier": ror,
            "disambiguation-source": "ROR",
          },
        },
      },
    },
  ],
});

const RECORD = {
  person: { name: { "given-names": { value: "Josiah" }, "family-name": { value: "Carberry" } } },
  "activities-summary": {
    employments: {
      "affiliation-group": [
        employment("GFZ Helmholtz Centre for Geosciences", "https://ror.org/04z8jg394"),
        employment("Brown University", "https://ror.org/05gq02987", "1999"),
      ],
    },
  },
};

const HITS = {
  "expanded-result": [
    {
      "orcid-id": "0000-0002-1825-0097",
      "given-names": "Josiah",
      "family-names": "Carberry",
      "institution-name": ["Brown University"],
    },
  ],
};

/** Answers of the services that the test server cannot reach. */
async function standIn(page) {
  const query = (route, name) => new URL(route.request().url()).searchParams.get(name).toLowerCase();
  await page.route(API, (route) => route.fulfill({ contentType: "text/javascript", body: stub }));
  await page.route("**/api/v2/affiliations/search**", (route) => {
    const text = query(route, "q");
    return route.fulfill({ json: ORGANISATIONS.filter(({ name }) => name.toLowerCase().includes(text)) });
  });
  await page.route("**/data/funders.json", (route) => route.fulfill({ json: FUNDERS }));
  await page.route("**/api/v2/validation/identifier-type**", (route) =>
    route.fulfill({ json: { identifierType: query(route, "doi").includes("raid") ? "RAiD" : "DOI" } }),
  );
  await page.route("**/api/v2/doi/lookup/**", (route) => route.fulfill({ json: { found: false } }));
  await page.route("https://pub.orcid.org/**", (route) =>
    route.fulfill({ json: route.request().url().includes("expanded-search") ? HITS : RECORD }),
  );
}

/** Every test fails if the page reports an error or misses a file. */
export const test = base.extend({
  page: async ({ page }, use) => {
    const problems = [];
    page.on("pageerror", (error) => problems.push(`error: ${error.message}`));
    page.on("console", (message) => {
      if (message.type() === "error") {
        problems.push(`console: ${message.text()}`);
      }
    });
    page.on("response", (response) => {
      if (response.status() >= 400) {
        problems.push(`${response.status()}: ${response.url()}`);
      }
    });
    page.allowProblems = () => (problems.ignored = true);
    // Firefox reports an error if a page is left while it still loads a font.
    page.fontsLoaded = () => page.evaluate(() => document.fonts.ready.then(() => {}));
    for (const name of ["goto", "reload"]) {
      const leave = page[name].bind(page);
      page[name] = async (...options) => {
        await page.fontsLoaded();
        return leave(...options);
      };
    }
    await standIn(page);
    await use(page);
    if (!problems.ignored) {
      expect(problems).toEqual([]);
    }
  },
});

export { expect };

export async function open(page, address = "") {
  await page.goto(address);
  await expect(page.locator("#authors")).toBeVisible();
}

/** A file that ELMO wrote. The tests of the core compare with the same ones. */
export const reference = (name) =>
  readFileSync(new URL(`../../crates/relmo-core/tests/elmo/expected/${name}`, import.meta.url), "utf8");

/** Finds the text for a key such as `authors.addPerson` in one of the translations. */
export function texts(language) {
  const catalog = JSON.parse(readFileSync(new URL(`../../lang/${language}.json`, import.meta.url), "utf8"));
  return (key) => {
    const text = key.split(".").reduce((part, name) => part?.[name], catalog);
    if (typeof text !== "string") throw new Error(`${language}.json has no text for ${key}`);
    return text;
  };
}

/** One group of the form, found by its heading. */
export const section = (page, name) => page.getByRole("region", { name, exact: true });

/** The entry of a list that is chosen at the moment. */
export const chosen = (select) => select.locator("option:checked");

/** A field with exactly this name. The name does not contain the mark for required fields. */
export const field = (scope, name) =>
  scope.getByRole("textbox", { name, exact: true }).or(scope.getByRole("combobox", { name, exact: true }));

/** What was chosen from a vocabulary below this heading. The path is the name of its list. */
export const keywords = (scope, path) => scope.getByRole("list", { name: path, exact: true }).getByRole("listitem");

/** The suggestions below a field. The entries of ordinary lists are options, too. */
export const suggestions = (page) => page.locator('[role="option"]:visible');

/** Fills in everything that a submission needs. */
export async function fillRequired(page, title = "Seismic data") {
  const resource = section(page, "Resource Information");
  await field(resource, "Publication Year").fill("2026");
  await field(resource, "Resource Type").selectOption("Dataset");
  await field(resource, "Title").fill(title);
  const authors = section(page, "Authors");
  await authors.getByRole("button", { name: "Add person" }).click();
  await authors.getByLabel("Last Name").fill("Sample");
  await authors.getByLabel("First Name").fill("Erika");
  await authors.getByLabel("Contact person").check();
  await authors.getByLabel("Email address").fill("erika@example.org");
  await page.getByRole("textbox", { name: "Abstract" }).fill("What the data contains.");
  await field(page, "Date created").fill("2025-06-30");
  await expect(chosen(field(page, "License"))).toContainText("CC-BY-4.0");
}

/** Selects a button in the bar at the bottom. On phones, most of them are in a menu. */
export async function action(page, name) {
  await expect(page.locator("#action-submit")).toBeVisible();
  const button = page.locator(`#action-${name}`);
  if (!(await button.isVisible())) await page.locator("#action-more").click();
  await button.click();
}

/** Empties the form. */
export async function clear(page) {
  await action(page, "clear");
  await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
}

/** Saves the form under the name that the dialog suggests and returns the file. */
export async function save(page, format = "XML") {
  await action(page, format === "XML" ? "save-xml" : "save-jsonld");
  const [download] = await Promise.all([page.waitForEvent("download"), page.keyboard.press("Enter")]);
  const text = readFileSync(await download.path(), "utf8");
  return { name: download.suggestedFilename(), text };
}

/** Loads a file with this content into the form. */
export async function load(page, text, name = "dataset.xml") {
  await action(page, "load");
  await page.locator("#load-file").setInputFiles({ name, mimeType: "text/plain", buffer: Buffer.from(text) });
  await expect(page.getByRole("dialog")).toBeHidden();
}

/** Adds persons with these last names and closes their cards. */
export async function addPersons(page, ...names) {
  for (const name of names) {
    await addPerson(page, name);
  }
}

export async function addPerson(page, name, t = texts("en")) {
  await page.locator("#authors").getByRole("button", { name: t("authors.addPerson") }).first().click();
  await expect(page.locator('[id$="-last-name"]').last()).toBeFocused();
  await page.keyboard.type(name);
  await page.getByRole("button", { name: `${t("authors.editEntry")}: ${name}` }).click();
}

export function authorNames(page) {
  return page
    .locator("#authors ol > li")
    .evaluateAll((cards) => cards.map((card) => card.getAttribute("aria-label")));
}

/**
 * The bars at the top and bottom cover whatever is below them at the current scroll position. axe
 * counts that as a target that is too small, although scrolling uncovers it. Whether it happens
 * depends on where a browser scrolls to, so the bars take their place in the page for the check.
 */
async function releaseBars(page, release) {
  await page.evaluate((position) => {
    for (const bar of document.querySelectorAll(".page-header, .overview, .action-bar")) {
      bar.style.position = position;
      bar.style.top = position && "0";
    }
  }, release ? "relative" : "");
}

export async function expectAccessible(page) {
  await releaseBars(page, true);
  const { violations } = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"])
    .analyze();
  await releaseBars(page, false);
  const summary = violations.map(
    ({ id, nodes }) => `${id}: ${nodes.map((node) => `${node.target} ${node.failureSummary}`).join("\n")}`,
  );
  expect(summary).toEqual([]);
}

/** WCAG 1.4.10: nothing may need sideways scrolling. */
export async function expectNoSidewaysScrolling(page) {
  const overflow = await page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    return [...document.querySelectorAll("body *")]
      .filter((element) => element.checkVisibility() && !element.closest(".sr-only, .skip-link"))
      .filter((element) => element.getBoundingClientRect().right > width + 1)
      .map((element) => `${element.tagName}.${element.className} ends at ${element.getBoundingClientRect().right}`);
  });
  expect(overflow).toEqual([]);
}
