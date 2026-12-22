import { expect, open, test } from "./helpers.mjs";

async function openMenu(page, name) {
  const toggle = page.getByRole("button", { name: "Menü" });
  if ((await toggle.isVisible()) && (await toggle.getAttribute("aria-expanded")) === "false") {
    await toggle.click();
  }
  await page.getByRole("button", { name, exact: true }).click();
}

test("language follows the browser and remembers a choice", async ({ page }) => {
  await open(page);
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  await expect(page.getByRole("heading", { name: "Autorinnen und Autoren" })).toBeVisible();

  await openMenu(page, "Sprache");
  await page.getByRole("button", { name: "Français" }).click();
  await expect(page.getByRole("button", { name: "Ajouter une couverture" })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "fr");

  await page.reload();
  await expect(page.getByRole("button", { name: "Ajouter une couverture" })).toBeVisible();
});

test("dark mode is applied, remembered and can follow the system", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await open(page);
  const html = page.locator("html");
  await expect(html).toHaveAttribute("data-theme", "light");

  await openMenu(page, "Modus");
  await page.getByRole("button", { name: "Dunkel" }).click();
  await expect(html).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(html).toHaveAttribute("data-theme", "dark");
  await expect(page.locator("#authors")).toBeVisible();

  await openMenu(page, "Modus");
  await page.getByRole("button", { name: "Automatisch" }).click();
  await expect(html).toHaveAttribute("data-theme", "light");
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(html).toHaveAttribute("data-theme", "dark");
});

test("settings do not touch those of ELMO on the same host", async ({ page }) => {
  await open(page);
  await openMenu(page, "Modus");
  await page.getByRole("button", { name: "Dunkel" }).click();
  await openMenu(page, "Sprache");
  await page.getByRole("button", { name: "English" }).click();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  const keys = await page.evaluate(() => Object.keys(localStorage).sort());
  expect(keys).toEqual(["relmo.language", "relmo.theme"]);
});

test("menus work with the keyboard", async ({ page, isMobile }) => {
  test.skip(isMobile, "phones have no keyboard");
  await open(page);
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Zum Formular springen" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("main")).toBeFocused();

  const button = page.getByRole("button", { name: "Modus", exact: true });
  await button.focus();
  await page.keyboard.press("Enter");
  await expect(button).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Automatisch" })).toBeFocused();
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
  await openMenu(page, "Sprache");
  await expect(page.getByRole("button", { name: "English" })).toBeVisible();
  await page.mouse.click(20, 500);
  await expect(page.getByRole("button", { name: "English" })).toBeHidden();
});

test("about shows the version and returns the focus", async ({ page }) => {
  await open(page);
  await openMenu(page, "Hilfe");
  await page.getByRole("button", { name: "Über" }).click();
  await expect(page.getByRole("dialog", { name: "Über" })).toContainText("RELMO 0.");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.getByRole("button", { name: "Hilfe", exact: true })).toBeFocused();
});
