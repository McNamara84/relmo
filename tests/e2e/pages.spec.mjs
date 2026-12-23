import { expect, expectAccessible, open, test, texts } from "./helpers.mjs";

test("help for a field is a part of the guide", async ({ page }) => {
  await open(page);
  const button = page.getByRole("button", { name: "Help: Resource Type" });
  await button.click();
  const dialog = page.getByRole("dialog", { name: "Help: Resource Type" });
  // This definition comes from ERNIE.
  await expect(dialog).toContainText("Data encoded in a defined structure");
  await page.keyboard.press("Escape");
  await expect(button).toBeFocused();
});

test("every help button has a text", async ({ page }) => {
  await open(page);
  await page.locator("#authors").getByRole("button", { name: "Add person" }).click();
  await page.locator("#contributors").getByRole("button", { name: "Add person" }).click();
  await page.getByRole("button", { name: "Add related work" }).click();
  await page.getByRole("button", { name: "Add another title" }).click();
  const buttons = page.getByRole("button", { name: /^Help: / });
  await expect(buttons.first()).toBeVisible();
  // Clicks and searching for the role every time would take WebKit more than a minute.
  for (const id of await buttons.evaluateAll((all) => all.map((button) => button.id))) {
    await page.locator(`#${id}`).press("Enter");
    await expect(page.locator("#help .guide")).toHaveText(/\w{3}/);
    await page.keyboard.press("Escape");
  }
});

test("the guide shows what belongs to this edition", async ({ page }) => {
  await page.goto("guide");
  await expect(page).toHaveTitle("Guide – RELMO – GFZ Metadata Editor");
  const guide = page.getByRole("article");
  await expect(guide).toContainText("GCMD Science Keywords");
  await expect(guide).not.toContainText("Originating Laboratories");
  await expect(guide).not.toContainText("EPOS Multi-Scale Laboratories");
  await expect(guide).not.toContainText("Characteristics of the model");
  // ERNIE does not offer this thesaurus at the moment.
  await expect(guide.getByRole("heading", { name: "GEMET Thesaurus" })).toHaveCount(0);
});

for (const [language, introduction, disclaimer] of [
  ["de", "Einführung", "Maßgeblich ist die englische Fassung"],
  ["fr", "Introduction", "La version anglaise fait foi"],
]) {
  test.describe(`in the language "${language}"`, () => {
    test.use({ locale: language });
    const t = texts(language);

    test("help, guide and privacy policy are translated", async ({ page }) => {
      await open(page);
      await page.getByRole("button", { name: `${t("header.help")}: ${t("resourceInfo.resourceType")}` }).click();
      await expect(page.locator("#help .guide")).toHaveAttribute("lang", language);
      await expect(page.locator("#help .guide h3")).toHaveText(t("resourceInfo.resourceType"));
      // The definitions come from ERNIE, which only has them in English.
      await expect(page.locator("#help .guide dl")).toHaveAttribute("lang", "en");

      await page.goto("guide");
      const article = page.getByRole("article");
      await expect(article).toHaveAttribute("lang", language);
      await expect(article.getByRole("heading").first()).toHaveText(introduction);
      await expect(page.getByText(disclaimer)).toBeHidden();
      await expectAccessible(page);

      await page.goto("privacy");
      await expect(article).toHaveAttribute("lang", language);
      await expect(page.getByText(disclaimer)).toBeVisible();
      await expectAccessible(page);
    });
  });
}

test("the contents and a link lead to a section", async ({ page }) => {
  await page.goto("guide#help-relatedwork-fg");
  const heading = page.getByRole("heading", { name: "Related Work" });
  await expect(heading).toBeInViewport();
  const contents = page.getByRole("navigation", { name: "Contents" });
  if (!(await contents.getByRole("link").first().isVisible())) {
    await contents.getByText("Contents").click();
  }
  await contents.getByRole("link", { name: "Dates" }).click();
  await expect(page).toHaveURL(/guide#help-dates-fg$/);
  await expect(page.getByRole("heading", { name: "Dates", exact: true })).toBeInViewport();
});

test("the guide can be searched", async ({ page }) => {
  await page.goto("guide");
  const search = page.getByLabel("Search this guide");
  const status = page.getByRole("search").getByRole("status");
  await search.fill("timezone");
  await expect(status).toContainText(/\d+ matches/);
  await page.keyboard.press("Enter");
  await expect(status).toContainText("Match 1 of");
  await page.getByRole("button", { name: "Previous match" }).click();
  const [, position, count] = (await status.textContent()).match(/Match (\d+) of (\d+)/);
  expect(position).toBe(count);
  await search.fill("xyzzy");
  await expect(status).toHaveText("Nothing found.");
});

test("the end of the page leads to everything else", async ({ page }) => {
  await open(page);
  const footer = page.getByRole("contentinfo");
  await expect(footer.getByRole("link", { name: "Legal Notice" })).toHaveAttribute("href", /legal-notice$/);
  await expect(footer.getByRole("link", { name: "Privacy Policy" })).toHaveAttribute("href", "privacy");
  await expect(footer.getByRole("link", { name: "Guide" })).toHaveAttribute("href", "guide");
  const button = footer.getByRole("button", { name: /^Changelog \d/ });
  await button.click();
  await expect(page.getByRole("dialog", { name: "Changelog" })).toContainText("RELMO continues ELMO");
  await page.keyboard.press("Escape");
  await expect(button).toBeFocused();
});

test("the privacy policy has a page", async ({ page }) => {
  await page.goto("privacy");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Privacy Policy");
  await expect(page.getByRole("article")).toContainText("General Data Protection Regulation");
});
