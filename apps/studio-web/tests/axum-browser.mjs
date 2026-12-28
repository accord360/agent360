// Opt-in check for a generated GTM stack with a creator grant. No apply or inference.
// Set AGENT360_TEST_SETTINGS=preview to check a settings grant instead.
import assert from "node:assert/strict";
const { chromium } = await import(
  process.env.PLAYWRIGHT_MODULE || "playwright"
);
const origin = process.argv[2];
assert(
  /^http:\/\/127\.0\.0\.1:\d+$/.test(origin),
  "Pass the loopback origin for the disposable GTM stack.",
);
const token = process.env.AGENT360_TEST_STUDIO_TOKEN;
assert(token, "Supply the disposable GTM Studio token.");
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
const page = await browser.newPage({ viewport: { width: 1440, height: 960 } });
page.setDefaultTimeout(9000);
const errors = [];
page.on("pageerror", (e) => errors.push(e.name));

let stage = "connect";
const posts = new Set();
const legacy = [];
page.on("request", (req) => {
  const u = new URL(req.url());
  if (u.pathname.includes("_serverFn")) legacy.push(u.pathname);
  if (req.method() === "POST") posts.add(u.pathname);
});
const btn = (name) => page.getByRole("button", { name, exact: true }).first();
const go = async (path) => {
  await page.goto(origin + path);
};
async function verify() {
  await page.route("**/*", (r) =>
    r
      .request()
      .url()
      .startsWith(origin + "/")
      ? r.continue()
      : r.abort(),
  );
  await go("/agents");
  await page.locator("input[name=token]").fill(token);
  await btn("Connect").click();
  await btn("New agent").waitFor();
  console.log("OK authenticated Studio");
  if (process.env.AGENT360_TEST_SETTINGS === "preview") {
    stage = "linked agent settings";
    for (const id of ["gtm", "hr"]) {
      await go("/agents?component=agent%2F" + id);
      const panel = page.getByRole("region", { name: "Agent source settings" });
      await panel.waitFor();
      const name = panel.getByLabel("Display name");
      const original = await name.inputValue();
      const budget = panel.getByLabel("Max model calls");
      const model = panel.getByRole("combobox", { name: "Model" });
      assert(await btn("Review diff").isDisabled());
      await name.fill("Review " + id);
      await budget.fill("0");
      assert(await btn("Review diff").isDisabled());
      await budget.fill("3");
      await model.selectOption({ label: "flash · gemini-3.6-flash" });
      await btn("Review diff").click();
      await btn("Apply locally").waitFor();
      const diff = await panel.innerText();
      assert(diff.includes("agents/" + id + ".rs"));
      assert(diff.includes('LlmAgent::new("Review ' + id + '")'));
      assert(diff.includes('.prefer_profile("flash")'));
      assert(diff.includes("agent-defaults.json"));
      assert(diff.includes('"' + id + '": 3'));
      await btn("Back to editing").click();
      assert.equal(await btn("Apply locally").count(), 0);
      await btn("Cancel").click();
      assert.equal(await name.inputValue(), original);
      assert(await btn("Review diff").isDisabled());
      console.log("Verified settings review and cancellation for", id);
    }
    assert(!posts.has("/api/studio/v1/git-apply"));
    assert.deepEqual(errors, []);
    return;
  }
  const agent = "/agents?component=agent%2Fgtm&tab=";
  const workflow =
    "/triggered-workflows?component=" +
    encodeURIComponent('route/["daily-capacity",null]') +
    "&tab=";
  stage = "triggered graph";
  await go(workflow + "graph");
  const nodes = page.locator(".react-flow__node");
  await nodes.first().waitFor();
  const inspector = page.getByRole("region", { name: "Node inspector" });
  const select = page.locator(".flow-toolbar select");
  for (const re of [/^START$/, /^END$/, /Days Remaining/]) {
    let label = (await select.locator("option").allTextContents()).find((v) =>
      re.test(v),
    );
    if (!label) {
      console.log("option count", await select.locator("option").count());
      throw Error("missing step");
    }
    await select.selectOption({ label });
    await btn("Focus step").click();
    await inspector.getByText(re).first().waitFor();
  }
  const rects = await nodes.evaluateAll((els) =>
    els.map((el) => el.getBoundingClientRect().toJSON()),
  );
  assert(
    rects.length >= 7 &&
      rects.every(
        (a, i) =>
          a.width > 0 &&
          rects
            .slice(i + 1)
            .every(
              (b) =>
                a.right <= b.left ||
                b.right <= a.left ||
                a.bottom <= b.top ||
                b.bottom <= a.top,
            ),
      ),
  );
  assert((await page.locator(".react-flow__edge").count()) >= 6);
  await nodes.filter({ hasText: "Planning Window" }).first().click();
  await inspector
    .getByText(/Planning Window/)
    .first()
    .waitFor();
  console.log(
    "OK graph with START, END, route, focus and click, no overlaps",
    rects.length,
  );
  for (const path of [agent, workflow]) {
    stage = "runs";
    await go(path + "runs");
    await page
      .locator(".component-runs select[aria-label='Run status']")
      .selectOption({ index: 1 });
    await page.getByRole("region", { name: "Recent runs" }).waitFor();
    stage = "tests";
    await go(path + "tests");
    await page.getByRole("region", { name: "Automated tests" }).waitFor();
    console.log("OK Runs and Tests", path === agent ? "agent" : "workflow");
  }
  stage = "playground";
  await go(agent + "playground");
  await page.locator("textarea").first().waitFor();
  assert.equal(await page.getByText("Instructions & model").count(), 0);
  const text = page.locator("textarea").first();
  await text.fill("Verify consent and cancel.");
  const consent = page.waitForEvent("dialog").then(async (dialog) => {
    const question = dialog.message();
    await dialog.dismiss();
    assert(
      question.includes("Provider charges may apply") &&
        question.includes("Tools are simulated"),
    );
  });
  await Promise.all([btn("Send message").click(), consent]);
  console.log("OK private Playground with provider prompt cancelled");
  stage = "evals";
  await go("/evals");
  await page.getByRole("heading", { name: /eval/i }).first().waitFor();
  console.log("OK evals");
  stage = "surfaces";
  await go(agent + "surfaces");
  await btn("Configure Web").click();
  await page.getByRole("region", { name: "Web setup" }).waitFor();
  await btn("Configure Slack").click();
  const slack = page.getByRole("region", { name: "Slack setup" });
  await slack.waitFor();
  await slack.locator("select").first().selectOption("socket");
  await btn("Preview manifest").click();
  await slack
    .locator("pre")
    .filter({ hasText: "socket_mode_enabled" })
    .first()
    .waitFor();
  assert(!/xoxb-|xapp-/.test(await slack.innerText()));
  console.log(
    "OK Web, Slack, socket manifest, no Slack message or credential change",
  );
  stage = "new agent";
  await go("/agents");
  await btn("New agent").click();
  await page.getByLabel("Agent name").fill("Studio Verification Assistant");
  await page.getByLabel("Model profile").selectOption("flash-lite");
  await page.getByLabel("Instructions").fill("Answer product questions.");
  for (const id of ["Slack", "Web"]) {
    const box = page
      .locator(".surface-choices label")
      .filter({ hasText: id })
      .getByRole("checkbox");
    if (!(await box.isChecked())) await box.click();
  }
  await btn("Review Rust").click();
  await btn("Apply locally").waitFor();
  assert(await btn("Apply locally").isEnabled());
  console.log("OK agent review, both surfaces, no apply");
  stage = "new workflow";
  await go("/triggered-workflows");
  await btn("New triggered workflow").click();
  await page.getByLabel("Trigger ID").fill("verification-daily");
  await page.getByLabel("New workflow ID").fill("verification-reports");
  const add = async (name) => {
    await btn("Add step").click();
    await page.getByRole("menuitem", { name, exact: true }).click();
  };
  await add("Format text");
  await page.getByLabel("Text template").fill("Review this event.\n{{input}}");
  await add("Request approval");
  await page.getByLabel("Reviewer ID").fill("demo-owner");
  await add("Run project step");
  await page
    .getByRole("combobox", { name: "Project step" })
    .selectOption("internal-draft");
  await btn("Move step 3 up").click();
  await btn("Review Rust").click();
  await btn("Apply locally").waitFor();
  assert(await btn("Apply locally").isEnabled());
  console.log("OK workflow ordered step review, no apply");
  assert.equal(legacy.length, 0);
  assert([...posts].every((p) => p.startsWith("/api/studio/v1/")));
  console.log(
    "All POST requests used /api/studio/v1, distinct API paths",
    posts.size,
  );
  assert.deepEqual(errors, []);
}
try {
  await verify();
} catch (error) {
  console.error("Browser check failed", stage, error.name);
  process.exitCode = 1;
} finally {
  await browser.close();
}
