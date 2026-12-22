import { CONFIGURED, PROXY } from "./addresses.mjs";
import { expect, open, test } from "./helpers.mjs";

for (const [name, address] of [
  ["configured path", `http://${CONFIGURED}/relmo/`],
  ["path from the proxy", `http://${PROXY}/relmo-msl/`],
]) {
  test(`the same build works under its ${name}`, async ({ page }) => {
    const requests = [];
    page.on("request", (request) => requests.push(request.url()));
    await open(page, address);
    await page.getByRole("button", { name: "Open Thesaurus" }).first().click();
    await expect(page.getByRole("tree")).toBeVisible();
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Help: Publication Year (YYYY)" }).click();
    await expect(page.getByRole("dialog")).toContainText("publicly available");
    for (const view of ["guide", "privacy"]) {
      await page.goto(address + view);
      await expect(page.locator("#guide h2").first()).toBeVisible();
      await page.fontsLoaded();
      await page.getByRole("link", { name: "Back to the form" }).click();
      await expect(page).toHaveURL(address);
      await expect(page.locator("#authors")).toBeVisible();
    }
    expect(requests.length).toBeGreaterThan(8);
    expect(requests.filter((url) => !url.startsWith(address) && !url.startsWith("data:"))).toEqual([]);
  });
}

test("the address without a slash leads to the form", async ({ page }) => {
  await open(page, `http://${CONFIGURED}/relmo`);
  expect(page.url()).toBe(`http://${CONFIGURED}/relmo/`);
});

test("variant and title come from the configuration", async ({ page }) => {
  await open(page, `http://${PROXY}/relmo-msl/`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("RELMO for MSL");
  await expect(page.locator(".page-subheader")).toContainText("MSL");
  await expect(page).toHaveTitle("RELMO for MSL");
});
