import { expect, expectAccessible, field, fillRequired, load, open, reference, save, section, test } from "./helpers.mjs";

test.beforeEach(async ({ page }) => open(page));

const title = (page) => field(page, "Title");
const status = (page) => page.locator("#draft-status");

test("an incomplete form can be saved and loaded", async ({ page }) => {
  await title(page).fill("Not finished <yet> & more");
  const file = await save(page);
  expect(file.name).toMatch(/^dataset_\d{8}_\d{6}\.xml$/);
  expect(file.text).toContain("Not finished &lt;yet&gt; &amp; more");
  await expect(status(page)).toContainText("Saved manually at");
  await title(page).fill("Something else");
  await load(page, file.text);
  await expect(title(page)).toHaveValue("Not finished <yet> & more");
});

test("the name of a file can be chosen, but not be empty", async ({ page }) => {
  await page.getByRole("button", { name: "Save as XML" }).click();
  const name = page.getByLabel("Filename");
  await name.fill("");
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(name).toHaveAccessibleDescription(/Please enter a filename/);
  await name.fill("mine.xml");
  const download = page.waitForEvent("download");
  await page.keyboard.press("Enter");
  expect((await download).suggestedFilename()).toBe("mine.xml");
});

// The files contain every group of the form.
for (const name of ["full", "authors", "contributors", "coverages", "funding", "keywords", "related-works", "quirks"]) {
  test(`saving, loading and saving again changes nothing (${name})`, async ({ page }) => {
    await load(page, reference(`${name}.xml`));
    const first = await save(page);
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
    await expect(title(page)).toHaveValue("");
    await load(page, first.text);
    const second = await save(page);
    expect(second.text).toBe(first.text);
  });
}

test("files keep the ROR ID of an institution", async ({ page }) => {
  const institution = (kind, type = "") => `<${kind} ${type}>
      <${kind}Name nameType="Organizational">GFZ Data Services</${kind}Name>
      <nameIdentifier nameIdentifierScheme="ROR" schemeURI="https://ror.org">https://ror.org/04z8jg394</nameIdentifier>
    </${kind}>`;
  await load(
    page,
    `<resource xmlns="http://datacite.org/schema/kernel-4">
      <creators>${institution("creator")}</creators>
      <contributors>${institution("contributor", 'contributorType="Distributor"')}</contributors>
    </resource>`,
  );
  for (const [name, kind] of [
    ["Authors", "author"],
    ["Contributors", "contributor"],
  ]) {
    await section(page, name).getByRole("button", { name: `Edit ${kind} entry: GFZ Data Services` }).click();
    await expect(field(section(page, name), "ROR ID of the institution")).toHaveValue("04z8jg394");
  }
  const { text } = await save(page);
  expect(text.match(/<nameIdentifier [^>]*nameIdentifierScheme="ROR"[^>]*>https:\/\/ror\.org\/04z8jg394</g)).toHaveLength(2);
});

test("JSON-LD can be loaded again", async ({ page }) => {
  await load(page, reference("full.xml"));
  const first = await save(page, "JSON-LD");
  expect(first.name).toMatch(/\.jsonld$/);
  await load(page, first.text, first.name);
  const second = await save(page, "JSON-LD");
  expect(JSON.parse(second.text)).toEqual(JSON.parse(first.text));
});

test("files that do not fit are refused", async ({ page }) => {
  await title(page).fill("Stays");
  await page.getByRole("button", { name: "Load", exact: true }).click();
  const dialog = page.getByRole("dialog");
  const choose = (name, text) =>
    page.locator("#load-file").setInputFiles({ name, mimeType: "text/plain", buffer: Buffer.from(text) });
  for (const [name, text] of [
    ["notes.txt", "text"],
    ["broken.xml", "<a><b></a>"],
    ["other.xml", "<html/>"],
    ["broken.jsonld", "{"],
  ]) {
    await choose(name, text);
    await expect(dialog.getByRole("alert")).toBeVisible();
  }
  await choose("broken.xml", '<?xml version="1.0"?>\n<a><b></a>');
  await expect(dialog.getByRole("alert")).toContainText("line 2, column");
  // Only the edition for gravity field models has the fields for this one.
  await choose("model.xml", reference("gravity-static.xml"));
  await expect(dialog).toContainText("Only the RELMO edition for gravity field models");
  const edition = dialog.getByRole("link", { name: /^Open the edition for gravity field models/ });
  await expect(edition).toHaveAttribute("href", "/relmo-gem/");
  await page.keyboard.press("Escape");
  await expect(title(page)).toHaveValue("Stays");
});

test("whatever the form cannot take over is listed", async ({ page }) => {
  await page.locator("#action-load").click();
  const text = `<?xml version="1.0"?><resource xmlns="http://datacite.org/schema/kernel-4">
    <titles><title>From elsewhere</title></titles><publisher>Another Publisher</publisher>
    <sizes><size>15 pages</size><size>6 MB</size></sizes><version>1</version>
    <dates><date dateType="Created">2020-05</date></dates></resource>`;
  await page.locator("#load-file").setInputFiles({ name: "data.xml", mimeType: "text/xml", buffer: Buffer.from(text) });
  const dialog = page.getByRole("dialog", { name: "Some details cannot be taken over as they are" });
  await expect(dialog.locator("#left-out").getByRole("listitem")).toHaveText([
    /Another Publisher$/,
    "Further or incomplete dates: 2020-05 (Created)",
    "Sizes: 15 pages; 6 MB",
  ]);
  await expect(dialog.locator("#changed").getByRole("listitem")).toHaveText(["Version: 1 → 1.0"]);
  await expectAccessible(page);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(title(page)).toHaveValue("From elsewhere");
  await expect(field(page, "Date created")).toHaveValue("");
});

test("a license is recognised by its address, even without a type of resource", async ({ page }) => {
  const file = (address) => `<?xml version="1.0"?><resource xmlns="http://datacite.org/schema/kernel-4">
    <rightsList><rights rightsURI="${address}">A license</rights></rightsList></resource>`;
  for (const [address, identifier] of [
    ["http://creativecommons.org/licenses/by/4.0/legalcode", "CC-BY-4.0"],
    ["https://www.apache.org/licenses/LICENSE-2.0", "Apache-2.0"],
  ]) {
    await load(page, file(address));
    expect((await save(page)).text).toContain(`rightsIdentifier="${identifier}"`);
  }
});

test("400 related works load quickly and without a request for each", async ({ page }) => {
  const requests = [];
  page.on("request", (request) => requests.push(request.url()));
  const works = Array.from(
    { length: 400 },
    (_, index) =>
      `<relatedIdentifier relatedIdentifierType="DOI" relationType="Cites">10.1234/work-${index}</relatedIdentifier>`,
  );
  const text = `<?xml version="1.0"?><resource xmlns="http://datacite.org/schema/kernel-4"><titles><title>Many</title></titles>
    <relatedIdentifiers>${works.join("")}</relatedIdentifiers></resource>`;
  const start = Date.now();
  await load(page, text);
  await expect(section(page, "Related work").locator("ol > li")).toHaveCount(400);
  expect(Date.now() - start).toBeLessThan(10_000);
  expect(requests.filter((url) => url.includes("identifier-type"))).toEqual([]);
});

test("clearing asks first", async ({ page }) => {
  await fillRequired(page);
  const button = page.getByRole("button", { name: "Clear", exact: true });
  await button.click();
  await page.keyboard.press("Escape");
  await expect(button).toBeFocused();
  await expect(title(page)).toHaveValue("Seismic data");
  await button.click();
  await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
  await expect(title(page)).toHaveValue("");
  await expect(section(page, "Authors").locator("ol > li")).toHaveCount(0);
  await expect(page.locator('[aria-invalid="true"]')).toHaveCount(0);
});

test("a server that starts slowly does not mix up the first draft", async ({ page }) => {
  await page.context().clearCookies();
  await page.clock.install();
  let start;
  const pause = new Promise((resolve) => (start = resolve));
  const answer = async (route) => {
    await pause;
    // The request started without a cookie, so its answer brings a new one.
    await page.context().clearCookies();
    await route.continue();
  };
  await page.route("**/api/form/start", answer, { times: 1 });
  await page.reload();
  await title(page).fill("A draft");
  await page.clock.runFor(16_000);
  start();
  await expect(status(page)).toContainText("Draft saved at");
  await expect(page.getByRole("dialog")).toBeHidden();
  await page.reload();
  await page.getByRole("button", { name: "Restore draft" }).click();
  await expect(title(page)).toHaveValue("A draft");
});

test.describe("drafts", () => {
  test.beforeEach(async ({ page }) => {
    await page.clock.install();
    await page.reload();
    await expect(page.locator("#authors")).toBeVisible();
    await title(page).fill("A draft");
    // Text in a search field has not become an affiliation yet.
    await section(page, "Authors").getByRole("button", { name: "Add person" }).click();
    await page.getByRole("combobox", { name: "Affiliations" }).fill("Somewhere");
    await page.clock.runFor(16_000);
    await expect(status(page)).toContainText("Draft saved at");
  });

  test("a draft comes back after asking", async ({ page }) => {
    await page.reload();
    const dialog = page.getByRole("dialog", { name: "Restore autosaved draft" });
    await expect(dialog.getByRole("button", { name: "Restore draft" })).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "Restore draft" }).click();
    await expect(title(page)).toHaveValue("A draft");
    await expect(page.locator("#author-0, #author-1").first()).toContainText("Affiliations");
    await expect(page.getByRole("combobox", { name: "Affiliations" })).toHaveValue("Somewhere");
  });

  test("a draft can be discarded", async ({ page }) => {
    await page.reload();
    await page.getByRole("button", { name: "Discard draft" }).click();
    await expect(title(page)).toHaveValue("");
    await page.reload();
    await expect(page.locator("#authors")).toBeVisible();
    await expect(status(page)).toContainText("Autosave ready");
    await expect(page.getByRole("dialog")).toBeHidden();
  });

  test("typing without a pause is saved as well", async ({ page }) => {
    const saved = page.waitForRequest((request) => request.method() === "PUT");
    for (let step = 0; step < 6; step += 1) {
      await title(page).fill(`A draft ${step}`);
      await page.clock.runFor(2_000);
    }
    expect((await saved).postData()).toMatch(/A draft [34]/);
  });

  test("leaving the page saves the last change", async ({ page }) => {
    await title(page).fill("Just typed");
    await Promise.all([
      page.waitForRequest((request) => request.method() !== "GET" && request.url().includes("/api/v2/drafts/")),
      page.evaluate(() => window.dispatchEvent(new PageTransitionEvent("pagehide"))),
    ]);
    await expect(status(page)).toContainText("Draft saved at");
    await page.reload();
    await page.getByRole("button", { name: "Restore draft" }).click();
    await expect(title(page)).toHaveValue("Just typed");
  });

  test("the browser warns about changes that are not saved", async ({ page }) => {
    const warns = () =>
      page.evaluate(() => {
        const event = new Event("beforeunload", { cancelable: true });
        window.dispatchEvent(event);
        return event.defaultPrevented;
      });
    expect(await warns()).toBe(false);
    page.allowProblems();
    await page.route("**/api/v2/drafts/**", (route) => route.abort());
    await title(page).fill("Not saved yet");
    expect(await warns()).toBe(true);
    await page.unroute("**/api/v2/drafts/**");
    // Without another change, the editor tries again on its own.
    await page.clock.runFor(60_000);
    await expect(status(page)).toContainText("Draft saved at");
    expect(await warns()).toBe(false);
  });

  test("a failure is shown and the next change tries again", async ({ page }) => {
    page.allowProblems();
    await page.route("**/api/v2/drafts/**", (route) => route.abort());
    await title(page).fill("Changed");
    await page.clock.runFor(16_000);
    await expect(status(page)).toContainText("Autosave failed");
    await page.unroute("**/api/v2/drafts/**");
    await title(page).fill("Changed again");
    await page.clock.runFor(16_000);
    await expect(status(page)).toContainText("Draft saved at");
  });
});
