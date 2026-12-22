import { addPersons, authorNames, expect, open, test } from "./helpers.mjs";

test.beforeEach(async ({ page }) => open(page));

test("a person with contact details", async ({ page }) => {
  await expect(page.getByText("mindestens 1 Kontakt erforderlich")).toBeVisible();
  await page.getByRole("button", { name: "Person hinzufügen" }).click();
  await page.keyboard.type("Muster");
  await page.getByLabel("Vorname").fill("Erika");
  await page.getByLabel("ORCID").pressSequentially("https://orcid.org/0000-0002-1825-0097");
  await expect(page.getByLabel("ORCID")).toHaveValue("0000-0002-1825-0097");

  await page.getByLabel("Kontaktperson").check();
  await expect(page.getByText("mindestens 1 Kontakt erforderlich")).toBeHidden();
  const email = page.getByLabel("E-Mail-Adresse");
  await email.fill("erika@gfz");
  await expect(email).not.toHaveAttribute("aria-invalid", "true");
  await email.blur();
  await expect(email).toHaveAttribute("aria-invalid", "true");
  await expect(email).toHaveAccessibleDescription(/gültige E-Mail-Adresse/);
  await email.fill("erika.muster@gfz.de");
  await expect(email).not.toHaveAttribute("aria-invalid", "true");

  await page.getByLabel("Affiliations").fill("GFZ Potsdam");
  await page.keyboard.press("Enter");
  // Leaving the field keeps the text, even if the same click closes the card.
  await page.getByLabel("Affiliations").fill("Universität Potsdam");
  await page.getByRole("button", { name: "Autoreneintrag bearbeiten: Muster, Erika" }).click();
  await expect(page.locator("#author-0")).toContainText("ORCID 0000-0002-1825-0097 · GFZ Potsdam · Universität Potsdam");
});

test("an ORCID with a wrong check digit is reported", async ({ page }) => {
  await page.getByRole("button", { name: "Person hinzufügen" }).click();
  const orcid = page.getByLabel("ORCID");
  await orcid.pressSequentially("0000abc000218250098");
  await expect(orcid).toHaveValue("0000-0002-1825-0098");
  await orcid.blur();
  await expect(orcid).toHaveAccessibleDescription(/Prüfziffer ist ungültig/);
});

test("the type is locked as soon as something would get lost", async ({ page }) => {
  await page.getByRole("button", { name: "Person hinzufügen" }).click();
  await page.getByText("Institution", { exact: true }).click();
  await expect(page.getByLabel("Name der Autor Institution")).toBeVisible();
  await page.getByText("Person", { exact: true }).last().click();
  await page.getByLabel("Nachname").fill("Muster");
  await expect(page.getByRole("radio", { name: "Institution" })).toBeDisabled();
});

test("sorting with the keyboard keeps the focus and is announced", async ({ page }) => {
  await addPersons(page, "Alpha", "Beta", "Gamma");
  const handle = page.getByRole("button", { name: /Drag & Drop ändern: Alpha/ });
  await handle.focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator("[aria-live]")).toHaveText("Alpha: Position 2 von 3");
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
  await page.getByRole("button", { name: "nach oben verschieben: Gamma" }).click();
  await page.getByRole("button", { name: "nach oben verschieben: Gamma" }).click();
  expect(await authorNames(page)).toEqual(["Gamma", "Alpha", "Beta"]);
  // The used button is disabled at the top, so its neighbour takes over.
  await expect(page.getByRole("button", { name: "nach oben verschieben: Gamma" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "nach unten verschieben: Gamma" })).toBeFocused();
});

test("sorting by dragging", async ({ page, isMobile, browserName }) => {
  await addPersons(page, "Alpha", "Beta", "Gamma", "Delta");
  const centre = async (name) => {
    const box = await page.getByRole("button", { name: `Drag & Drop ändern: ${name}` }).boundingBox();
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
  await page.getByRole("button", { name: "Autoreneintrag entfernen: Alpha" }).click();
  await expect(page.getByRole("button", { name: "Autoreneintrag bearbeiten: Beta" })).toBeFocused();
  await page.getByRole("button", { name: "Autoreneintrag entfernen: Beta" }).click();
  await expect(page.getByRole("button", { name: "Person hinzufügen" })).toBeFocused();
});

test("closed cards show that something is missing", async ({ page }) => {
  await page.getByRole("button", { name: "Institution hinzufügen" }).click();
  await page.getByRole("button", { name: "Autoreneintrag bearbeiten: Eintrag ohne Namen" }).click();
  await expect(page.locator("#author-0")).toContainText("Angaben fehlen");
});
