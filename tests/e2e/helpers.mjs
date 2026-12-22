import { readFileSync } from "node:fs";

import { AxeBuilder } from "@axe-core/playwright";
import { test as base, expect } from "@playwright/test";

const stub = readFileSync(new URL("google-maps-stub.js", import.meta.url), "utf8");
const API = "https://maps.googleapis.com/**";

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
    await page.route(API, (route) => route.fulfill({ contentType: "text/javascript", body: stub }));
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

/** Finds the text for a key such as `authors.addPerson` in one of the translations. */
export function texts(language) {
  const catalog = JSON.parse(readFileSync(new URL(`../../lang/${language}.json`, import.meta.url), "utf8"));
  return (key) => {
    const text = key.split(".").reduce((part, name) => part?.[name], catalog);
    if (typeof text !== "string") throw new Error(`${language}.json has no text for ${key}`);
    return text;
  };
}

/** Adds persons with these last names and closes their cards. */
export async function addPersons(page, ...names) {
  for (const name of names) {
    await addPerson(page, name);
  }
}

export async function addPerson(page, name, t = texts("en")) {
  await page.getByRole("button", { name: t("authors.addPerson") }).click();
  await expect(page.locator('[id$="-last-name"]').last()).toBeFocused();
  await page.keyboard.type(name);
  await page.getByRole("button", { name: `${t("authors.editEntry")}: ${name}` }).click();
}

export function authorNames(page) {
  return page
    .locator("#authors ol > li")
    .evaluateAll((cards) => cards.map((card) => card.getAttribute("aria-label")));
}

export async function expectAccessible(page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"])
    .analyze();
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
