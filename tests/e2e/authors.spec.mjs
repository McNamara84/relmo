import { addPersons, authorNames, expect, field, open, section, suggestions, test } from "./helpers.mjs";

test.beforeEach(async ({ page }) => open(page));

const authors = (page) => section(page, "Authors");
const add = (page, what) => authors(page).getByRole("button", { name: `Add ${what}` }).click();

test("a person with contact details", async ({ page }) => {
  await expect(authors(page).getByText("at least 1 contact required")).toBeVisible();
  await add(page, "person");
  await page.keyboard.type("Sample");
  await page.getByLabel("First Name").fill("Erika");

  await page.getByLabel("Contact person").check();
  await expect(authors(page).getByText("at least 1 contact required")).toBeHidden();
  const email = page.getByLabel("Email address");
  await email.fill("erika@gfz");
  await expect(email).not.toHaveAttribute("aria-invalid", "true");
  await email.blur();
  await expect(email).toHaveAttribute("aria-invalid", "true");
  await expect(email).toHaveAccessibleDescription(/valid email address/);
  await email.fill("erika.sample@gfz.de");
  await expect(email).not.toHaveAttribute("aria-invalid", "true");

  // The website works without its protocol.
  const website = page.getByLabel("Website");
  await website.fill("example.org/erika");
  await website.blur();
  await expect(website).not.toHaveAttribute("aria-invalid", "true");
  await website.fill("not a website");
  await website.blur();
  await expect(website).toHaveAttribute("aria-invalid", "true");
});

test("affiliations with and without a ROR ID", async ({ page }) => {
  await add(page, "person");
  await page.keyboard.type("Sample");
  const input = page.getByRole("combobox", { name: "Affiliations" });
  await input.fill("G");
  await expect(page.getByText("Please type at least 2 characters.").first()).toBeVisible();
  await input.fill("GF");
  await expect(suggestions(page)).toContainText(["GFZ Helmholtz Centre for Geosciences"]);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("link", { name: "ROR 04z8jg394" })).toBeVisible();

  await input.fill("Institute of Examples");
  await expect(page.getByText("No ROR matches.").first()).toBeVisible();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: "Edit author entry: Sample" }).click();
  await expect(page.locator("#author-0")).toContainText("GFZ Helmholtz Centre for Geosciences · Institute of Examples");
});

test("an ORCID fills in the name and current affiliations", async ({ page }) => {
  await add(page, "person");
  await field(page, "ORCID").pressSequentially("https://orcid.org/0000-0002-1825-0097");
  await expect(field(page, "ORCID")).toHaveValue("0000-0002-1825-0097");
  await page.keyboard.press("Tab");
  await expect(page.getByLabel("Last Name")).toHaveValue("Carberry");
  await expect(page.getByLabel("First Name")).toHaveValue("Josiah");
  await expect(page.getByRole("link", { name: "ROR 04z8jg394" })).toBeVisible();
  await expect(page.locator("#author-0")).not.toContainText("Brown University");
});

test("an ORCID is found by name", async ({ page }) => {
  await add(page, "person");
  await page.getByRole("button", { name: "Search ORCID" }).click();
  const dialog = page.getByRole("dialog", { name: "Search ORCID" });
  await dialog.getByRole("button", { name: "Search", exact: true }).click();
  await expect(dialog).toContainText("Please enter at least a first or last name.");
  await dialog.getByLabel("Last Name").fill("Carberry");
  await page.keyboard.press("Enter");
  await expect(dialog).toContainText("Brown University");
  await dialog.getByRole("button", { name: "Accept: Carberry, Josiah" }).click();
  await expect(dialog).toBeHidden();
  await expect(field(page, "ORCID")).toHaveValue("0000-0002-1825-0097");
  await expect(page.getByLabel("Last Name")).toHaveValue("Carberry");
});

test("the form works while ORCID and ROR are away", async ({ page }) => {
  page.allowProblems();
  await page.route("https://pub.orcid.org/**", (route) => route.abort());
  await page.route("**/api/v2/affiliations/search**", (route) => route.fulfill({ status: 503, json: {} }));
  await add(page, "person");
  await page.getByRole("button", { name: "Search ORCID" }).click();
  await page.getByRole("dialog").getByLabel("Last Name").fill("Carberry");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toContainText("temporarily unavailable");
  await page.keyboard.press("Escape");
  await page.getByRole("combobox", { name: "Affiliations" }).fill("Somewhere");
  await expect(page.getByText("Search unavailable.").first()).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Remove affiliation: Somewhere" })).toBeVisible();
  await add(page, "institution");
  await page.keyboard.type("Elsewhere");
  await expect(page.getByText("The search in ROR is unavailable.").first()).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Edit author entry: Elsewhere" })).toBeVisible();
});

test("an ORCID with a wrong check digit is reported", async ({ page }) => {
  await add(page, "person");
  const orcid = field(page, "ORCID");
  await orcid.pressSequentially("0000abc000218250098");
  await expect(orcid).toHaveValue("0000-0002-1825-0098");
  await orcid.blur();
  await expect(orcid).toHaveAccessibleDescription(/checksum is invalid/);
});

test("the type is locked as soon as something would get lost", async ({ page }) => {
  await add(page, "person");
  const card = page.locator("#author-0");
  await card.getByText("Institution", { exact: true }).click();
  await expect(page.getByRole("combobox", { name: "Author Institution Name" })).toBeVisible();
  await card.getByText("Person", { exact: true }).last().click();
  await page.getByLabel("Last Name").fill("Sample");
  await expect(card.getByRole("radio", { name: "Institution" })).toBeDisabled();
});

test("sorting with the keyboard keeps the focus and is announced", async ({ page }) => {
  await addPersons(page, "Alpha", "Beta", "Gamma");
  const handle = page.getByRole("button", { name: "Drag & drop to change order: Alpha" });
  await handle.focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator(".sr-only[aria-live]")).toHaveText("Alpha: position 2 of 3");
  await expect(handle).toBeFocused();
  await page.keyboard.press("ArrowDown");
  expect(await authorNames(page)).toEqual(["Beta", "Gamma", "Alpha"]);
  await page.keyboard.press("ArrowDown");
  await expect(handle).toBeFocused();
  await page.keyboard.press("ArrowUp");
  expect(await authorNames(page)).toEqual(["Beta", "Alpha", "Gamma"]);
});

test("sorting with the buttons", async ({ page }) => {
  await addPersons(page, "Alpha", "Beta", "Gamma");
  await page.getByRole("button", { name: "Move author up: Gamma" }).click();
  await page.getByRole("button", { name: "Move author up: Gamma" }).click();
  expect(await authorNames(page)).toEqual(["Gamma", "Alpha", "Beta"]);
  // The used button is disabled at the top, so its neighbour takes over.
  await expect(page.getByRole("button", { name: "Move author up: Gamma" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Move author down: Gamma" })).toBeFocused();
});

test("sorting by dragging", async ({ page, isMobile, browserName }) => {
  await addPersons(page, "Alpha", "Beta", "Gamma", "Delta");
  const centre = async (name) => {
    const box = await page.getByRole("button", { name: `Drag & drop to change order: ${name}` }).boundingBox();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  };
  // All handles have to lie inside the window, otherwise the mouse would press beside the page.
  const showList = () => page.locator("#authors ol").evaluate((list) => list.scrollIntoView({ block: "center" }));

  // Fingers and mouse produce the same pointer events, but only fingers can scroll.
  // Playwright can drag with a finger only in Chromium.
  const touch = isMobile && browserName === "chromium" ? await page.context().newCDPSession(page) : null;
  const send = (type, points) => touch.send("Input.dispatchTouchEvent", { type, touchPoints: points });
  const drag = async (name, target, cancel = false) => {
    await showList();
    const from = await centre(name);
    const to = await centre(target);
    const steps = 8;
    if (touch) await send("touchStart", [from]);
    else {
      await page.mouse.move(from.x, from.y);
      await page.mouse.down();
    }
    for (let step = 1; step <= steps; step += 1) {
      const point = { x: from.x, y: from.y + ((to.y - from.y) * step) / steps };
      if (touch) await send("touchMove", [point]);
      else await page.mouse.move(point.x, point.y);
    }
    if (cancel) await page.keyboard.press("Escape");
    if (touch) await send("touchEnd", []);
    else await page.mouse.up();
  };

  await drag("Alpha", "Gamma");
  await expect.poll(() => authorNames(page)).toEqual(["Beta", "Gamma", "Alpha", "Delta"]);
  await drag("Delta", "Beta");
  await expect.poll(() => authorNames(page)).toEqual(["Delta", "Beta", "Gamma", "Alpha"]);
  // Every card has to lie in its new place, not only in the new order.
  await expect(page.locator("#authors li:not([data-moving='no'])")).toHaveCount(0);
  const tops = await page
    .locator("#authors ol > li")
    .evaluateAll((cards) => cards.map((card) => card.getBoundingClientRect().top - card.parentElement.getBoundingClientRect().top));
  expect(tops[0]).toBe(0);
  tops.slice(1).forEach((top, index) => expect(top).toBeGreaterThan(tops[index] + 40));

  if (!touch) {
    await drag("Alpha", "Delta", true);
    expect(await authorNames(page)).toEqual(["Delta", "Beta", "Gamma", "Alpha"]);
  }
});

test("removing an entry moves the focus to its neighbour", async ({ page }) => {
  await addPersons(page, "Alpha", "Beta");
  await page.getByRole("button", { name: "Remove author entry: Alpha" }).click();
  await expect(page.getByRole("button", { name: "Edit author entry: Beta" })).toBeFocused();
  await page.getByRole("button", { name: "Remove author entry: Beta" }).click();
  await expect(authors(page).getByRole("button", { name: "Add person" })).toBeFocused();
});

test("a removed entry can be brought back", async ({ page }) => {
  await addPersons(page, "Alpha", "Beta");
  const undo = page.getByRole("button", { name: "Undo" });
  await page.getByRole("button", { name: "Remove author entry: Alpha" }).click();
  await undo.click();
  await expect.poll(() => authorNames(page)).toEqual(["Alpha", "Beta"]);
  await expect(page.getByRole("button", { name: "Edit author entry: Alpha" })).toBeFocused();
  await expect(undo).toBeHidden();

  // An entry does not come back into another dataset.
  await page.getByRole("button", { name: "Remove author entry: Beta" }).click();
  await expect(undo).toBeVisible();
  await page.getByRole("button", { name: "Clear", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Clear", exact: true }).click();
  await expect(undo).toBeHidden();
});

test("closed cards show that something is missing", async ({ page }) => {
  await add(page, "institution");
  await page.getByRole("button", { name: "Edit author entry: Entry without a name" }).click();
  await expect(page.locator("#author-0")).toContainText("Details missing");
});

test("an institution has a ROR ID of its own", async ({ page }) => {
  await add(page, "institution");
  const name = page.getByRole("combobox", { name: "Author Institution Name" });
  const ror = field(page, "ROR ID of the institution");
  await expect(name).toBeFocused();
  await page.keyboard.type("GF");
  await expect(suggestions(page)).toContainText(["GFZ Helmholtz Centre for Geosciences"]);
  await expect(suggestions(page)).toContainText(["https://ror.org/04z8jg394"]);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(name).toHaveValue("GFZ Helmholtz Centre for Geosciences");
  await expect(ror).toHaveValue("04z8jg394");
  await expect(suggestions(page)).toHaveCount(0);

  // The name can be corrected, and another suggestion replaces both.
  await name.fill("GFZ Data Services");
  await expect(ror).toHaveValue("04z8jg394");
  await name.fill("Potsdam");
  await suggestions(page).filter({ hasText: "University of Potsdam" }).click();
  await expect(ror).toHaveValue("03bnmw459");

  await ror.fill("https://ror.org/04z8jg395");
  await expect(ror).toHaveValue("04z8jg395");
  await ror.blur();
  await expect(ror).toHaveAttribute("aria-invalid", "true");
  await expect(ror).toHaveAccessibleDescription(/valid ROR ID/);
  await ror.fill("https://ror.org/04z8jg394");
  await expect(ror).not.toHaveAttribute("aria-invalid", "true");

  // The ID alone keeps the type, too.
  await name.fill("");
  await expect(page.getByRole("radio", { name: "Person" })).toBeDisabled();
  await name.fill("GFZ Data Services");
  await expect(page.getByText("No institution with this name in ROR.").first()).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Edit author entry: GFZ Data Services" }).click();
  await expect(page.locator("#author-0")).toContainText("ROR 04z8jg394");
});

test("contributors need a role that fits to them", async ({ page }) => {
  const contributors = section(page, "Contributors");
  await contributors.getByRole("button", { name: "Add Person" }).click();
  await expect(contributors.getByText("at least 1 contact required")).toBeHidden();
  await contributors.getByLabel("Last Name").fill("Helper");
  const roles = contributors.getByRole("combobox", { name: "Role(s)" });
  await roles.click();
  await expect(suggestions(page).filter({ hasText: "Hosting Institution" })).toBeHidden();
  await suggestions(page).filter({ hasText: "Contact Person" }).click();
  await contributors.getByLabel("Email address").fill("helper@example.org");
  await expect(authors(page).getByText("at least 1 contact required")).toBeHidden();

  await contributors.getByRole("button", { name: "Add Institution" }).click();
  await contributors.getByRole("combobox", { name: "Institution Name" }).fill("Laboratory");
  await contributors.getByRole("combobox", { name: "Role(s)" }).last().click();
  await expect(suggestions(page).filter({ hasText: "Contact Person" })).toBeHidden();
  await page.keyboard.press("Escape");
  await contributors.getByRole("button", { name: "Edit contributor entry: Laboratory" }).click();
  await expect(contributors.getByRole("listitem", { name: "Laboratory" })).toContainText("Details missing");
});
