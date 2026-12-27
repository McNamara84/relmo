import { action, expect, field, fillRequired, open, section, test } from "./helpers.mjs";

const submit = (page) => page.locator("#action-submit").click();
const dialog = (page) => page.getByRole("dialog", { name: "Submit Dataset" });
const send = (page) => dialog(page).getByRole("button", { name: "Submit" }).click();

test.beforeEach(async ({ page }) => open(page));

test("a list leads to everything that is missing", async ({ page }) => {
  await section(page, "Authors").getByRole("button", { name: "Add person" }).click();
  await page.keyboard.type("Sample");
  await page.getByRole("button", { name: "Edit author entry: Sample" }).click();
  await page.getByRole("button", { name: "Add related work" }).click();
  await field(page, "Identifier").fill("https://example.org/article");
  // The list has to open the abstract again.
  await page.getByRole("button", { name: "Methods", exact: true }).click();
  await submit(page);
  const list = page.getByRole("dialog", { name: "Submission not possible" });
  for (const name of ["Publication Year", "Resource Type", "Title", "License", "Contact person", "Abstract", "Relation"]) {
    await expect(list.getByRole("listitem").filter({ hasText: name })).not.toHaveCount(0);
  }
  await list.getByRole("button", { name: /Abstract/ }).click();
  await expect(list).toBeHidden();
  const abstract = page.getByRole("textbox", { name: "Abstract" });
  await expect(abstract).toBeFocused();
  await expect(abstract).toHaveAttribute("aria-invalid", "true");
  await abstract.fill("Something");
  await expect(abstract).not.toHaveAttribute("aria-invalid", "true");
});

test("the list names a DOI that cannot be submitted, too", async ({ page }) => {
  await page.route("**/api/v2/doi/lookup/**", (route) => route.fulfill({ json: { found: false } }));
  await field(section(page, "Resource Information"), "Title").fill("Only a title");
  await page.getByRole("button", { name: "Edit submission DOI" }).click();
  await field(section(page, "Resource Information"), "DOI").fill("10.5880/unknown");
  await submit(page);
  const list = page.getByRole("dialog", { name: "Submission not possible" });
  await expect(list.getByRole("listitem").filter({ hasText: "Abstract" })).toHaveCount(1);
  await list.getByRole("button", { name: /^DOI: .*not in public DataCite records/ }).click();
  const doi = field(section(page, "Resource Information"), "DOI");
  await expect(doi).toBeFocused();
  await expect(doi).toHaveAttribute("aria-invalid", "true");
});

test("without a type of resource, the license leads there", async ({ page }) => {
  await submit(page);
  const list = page.getByRole("dialog", { name: "Submission not possible" });
  await expect(section(page, "Authors").getByText("Please add at least one author")).toBeVisible();
  await list.getByRole("button", { name: /License/ }).click();
  await expect(field(page, "Resource Type")).toBeFocused();
});

test("a complete dataset is sent with its description", async ({ page }) => {
  await fillRequired(page);
  const sent = page.waitForRequest((request) => request.url().endsWith("/api/form/submit"));
  await submit(page);
  await dialog(page).getByLabel("Urgency").selectOption({ index: 1 });
  await dialog(page).getByLabel("URL to data").fill("example.org/data");
  await page
    .locator("#submit-description")
    .setInputFiles({ name: "description.pdf", mimeType: "application/pdf", buffer: Buffer.from("%PDF-1.7\n") });
  await expect(dialog(page)).toContainText("description.pdf");
  await dialog(page).getByRole("checkbox").check();
  await send(page);
  await expect(page.getByRole("dialog")).toContainText("Your metadata has been submitted");
  expect((await sent).postData()).toContain("Seismic data");
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).last().click();
  await expect(field(page, "Title")).toHaveValue("Seismic data");
});

test("consent is needed, and the file has to fit", async ({ page }) => {
  await fillRequired(page);
  await submit(page);
  const button = dialog(page).getByRole("button", { name: "Submit" });
  await expect(button).toBeDisabled();
  await dialog(page).getByRole("checkbox").check();
  await expect(button).toBeEnabled();
  await page
    .locator("#submit-description")
    .setInputFiles({ name: "description.exe", mimeType: "text/plain", buffer: Buffer.from("x") });
  await expect(dialog(page)).toContainText("Please choose a PDF, DOC or DOCX file.");
  await page
    .locator("#submit-description")
    .setInputFiles({ name: "large.pdf", mimeType: "application/pdf", buffer: Buffer.alloc(10 * 1024 * 1024 + 1) });
  await expect(dialog(page)).toContainText("must not be larger than 10 MB");
  await page
    .locator("#submit-description")
    .setInputFiles({ name: "empty.pdf", mimeType: "application/pdf", buffer: Buffer.alloc(0) });
  await expect(dialog(page)).toContainText("This file is empty.");
});

test("a refusal of the server is explained and nothing gets lost", async ({ page }) => {
  page.allowProblems();
  await fillRequired(page);
  await submit(page);
  await dialog(page).getByLabel("Urgency").selectOption({ index: 1 });
  await dialog(page).getByRole("checkbox").check();
  await page.route("**/api/form/submit", (route) => route.abort());
  await send(page);
  await expect(dialog(page).locator(".notice-danger")).toBeVisible();
  await page.unroute("**/api/form/submit");
  await send(page);
  await expect(page.getByRole("dialog")).toContainText("Your metadata has been submitted");
});

test("programs that fill in every field are refused", async ({ page }) => {
  page.allowProblems();
  await fillRequired(page);
  await submit(page);
  await dialog(page).getByLabel("Urgency").selectOption({ index: 1 });
  await dialog(page).getByRole("checkbox").check();
  await dialog(page).locator(".trap input").evaluate((input) => {
    input.value = "https://spam.example";
    input.dispatchEvent(new InputEvent("input", { bubbles: true }));
  });
  await send(page);
  await expect(dialog(page).locator(".notice-danger")).toBeVisible();
});

test("feedback needs one answer", async ({ page, isMobile }) => {
  await action(page, "feedback");
  const feedback = page.getByRole("dialog", { name: "User Feedback" });
  const button = feedback.getByRole("button", { name: "Send Feedback" });
  await expect(button).toBeDisabled();
  await feedback.getByRole("textbox").nth(2).fill("It is quick.");
  await button.click();
  await expect(feedback).toContainText("Thanks for your feedback!");
  await feedback.getByRole("button", { name: "Close" }).last().click();
  await expect(page.locator(isMobile ? "#action-more" : "#action-feedback")).toBeFocused();
});
