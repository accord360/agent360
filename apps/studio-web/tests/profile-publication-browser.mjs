// Only use the unlinked disposable Compose fixture on a private network,
// with an inert Gemini credential, tmpfs Postgres and Slack disabled.
import assert from "node:assert/strict";
export async function checkProfilePublication(page) {
  assert.equal(new URL(page.url()).origin, "http://127.0.0.1:43612");
  const component = (section, id, tab) =>
    page.goto(
      new URL(
        "/" + section + "?component=" + encodeURIComponent(id) + "&tab=" + tab,
        page.url(),
      ).href,
    );
  const btn = (name) => page.getByRole("button", { name, exact: true }).first();
  page.setDefaultTimeout(9500);
  const sel = page
    .getByRole("combobox", { name: "Model", exact: true })
    .first();
  await component("agents", "agent/hr", "settings");
  const hr = await sel.inputValue();
  await component("agents", "agent/gtm", "settings");
  const old = await sel.inputValue();
  const choices = await sel.locator("option").allTextContents();
  console.log(choices);
  assert.equal(choices.length, 3);
  await btn("Edit settings").click();
  assert(!(await sel.isDisabled()));
  const alt = choices.findIndex((s) => s.includes("3.6-flash"));
  await sel.selectOption({ index: alt });
  const changed = await sel.inputValue();
  assert.notEqual(changed, old);
  await page
    .locator(".agent-model")
    .getByRole("button", { name: "Review and save" })
    .click();
  await btn("Publish model").click();
  await page
    .getByText(/Model published\./)
    .first()
    .waitFor();
  await component("agents", "agent/gtm", "settings");
  assert.equal((await sel.inputValue()) === changed, true);
  await component("agents", "agent/hr", "settings");
  assert.equal((await sel.inputValue()) === hr, true);
  console.log(
    "GTM switched after review and publish. HR kept its original selection. No inference requested.",
  );
}
