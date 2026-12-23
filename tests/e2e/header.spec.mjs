import { expect, open, test, texts } from "./helpers.mjs";

async function openMenu(page, name, menu = "Menu") {
  const toggle = page.getByRole("button", { name: menu });
  if ((await toggle.isVisible()) && (await toggle.getAttribute("aria-expanded")) === "false") {
    await toggle.click();
  }
  await page.getByRole("button", { name, exact: true }).click();
}

test.describe("in a German browser", () => {
  test.use({ locale: "de-DE" });

  test("language follows the browser and remembers a choice", async ({ page }) => {
    const [german, french] = [texts("de"), texts("fr")];
    await open(page);
    await expect(page.locator("html")).toHaveAttribute("lang", "de");
    await expect(page.getByRole("heading", { name: german("authors.stackTitle") })).toBeVisible();

    await openMenu(page, german("header.language"), german("relmo.menu"));
    await page.getByRole("button", { name: "Français" }).click();
    await expect(page.getByRole("button", { name: french("relmo.map.add") })).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");
    // Zero is singular in French.
    await expect(page.locator("#authors .badge").first()).toHaveText("0 entrée");

    await page.reload();
    await expect(page.getByRole("button", { name: french("relmo.map.add") })).toBeVisible();
  });
});

test("dark mode is applied, remembered and can follow the system", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await open(page);
  const html = page.locator("html");
  await expect(html).toHaveAttribute("data-theme", "light");

  await openMenu(page, "Mode");
  await page.getByRole("button", { name: "Dark" }).click();
  await expect(html).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(html).toHaveAttribute("data-theme", "dark");
  await expect(page.locator("#authors")).toBeVisible();

  await openMenu(page, "Mode");
  await page.getByRole("button", { name: "Automatic" }).click();
  await expect(html).toHaveAttribute("data-theme", "light");
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(html).toHaveAttribute("data-theme", "dark");
});

test("settings do not touch those of ELMO on the same host", async ({ page }) => {
  await open(page);
  await openMenu(page, "Mode");
  await page.getByRole("button", { name: "Dark" }).click();
  await openMenu(page, "Language");
  await page.getByRole("button", { name: "English" }).click();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  const keys = await page.evaluate(() => Object.keys(localStorage).sort());
  expect(keys).toEqual(["relmo.language", "relmo.theme"]);
});

test("menus work with the keyboard", async ({ page, isMobile }) => {
  test.skip(isMobile, "phones have no keyboard");
  await open(page);
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Skip to the form" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("main")).toBeFocused();

  const button = page.getByRole("button", { name: "Mode", exact: true });
  await button.focus();
  await page.keyboard.press("Enter");
  await expect(button).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Automatic" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(button).toBeFocused();
  await expect(button).toHaveAttribute("aria-expanded", "false");

  // Leaving the list with Tab closes it.
  await page.keyboard.press("Enter");
  for (let step = 0; step < 4; step += 1) {
    await page.keyboard.press("Tab");
  }
  await expect(button).toHaveAttribute("aria-expanded", "false");
});

test("a click elsewhere closes a menu", async ({ page }) => {
  await open(page);
  await openMenu(page, "Language");
  await expect(page.getByRole("button", { name: "English" })).toBeVisible();
  await page.mouse.click(20, 500);
  await expect(page.getByRole("button", { name: "English" })).toBeHidden();
});

test("about shows the version and returns the focus", async ({ page }) => {
  await open(page);
  await openMenu(page, "Help");
  await page.getByRole("button", { name: "About" }).click();
  await expect(page.getByRole("dialog", { name: "About RELMO" })).toContainText("RELMO 0.");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.getByRole("button", { name: "Help", exact: true })).toBeFocused();
});

test("the help can be switched off", async ({ page }) => {
  await open(page);
  const buttons = page.getByRole("button", { name: /^Help: / });
  await expect(buttons.first()).toBeVisible();
  await openMenu(page, "Help");
  await page.getByRole("button", { name: "Off", exact: true }).click();
  await expect(buttons).toHaveCount(0);
  await page.reload();
  await expect(page.locator("#authors")).toBeVisible();
  await expect(buttons).toHaveCount(0);
  await openMenu(page, "Help");
  await page.getByRole("button", { name: "On", exact: true }).click();
  await expect(buttons.first()).toBeVisible();
});
