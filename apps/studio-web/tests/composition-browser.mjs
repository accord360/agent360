import assert from "node:assert/strict";
export async function checkComposition(page, evidence = async () => {}) {
  const base = new URL(page.url());
  assert.equal(base.hostname, "127.0.0.1");
  assert(!["3000", "3612", ""].includes(base.port));
  const open = async (route) => {
    await page.goto(base.origin + route);
    await page
      .getByText("development", { exact: true })
      .first()
      .waitFor({ state: "attached" });
  };
  const button = (name) =>
    page.getByRole("button", { name, exact: true }).first();
  const words = async () => page.locator("body").innerText();
  const uncluttered = async () =>
    assert.doesNotMatch(
      await words(),
      /Advanced\b|Registry\b|Project components|Continuation 1|Memory policies 2|Model definitions|agent360_src|(?:workflow|step|trigger|agent)\/\[|Generation \d/,
    );
  const use = async (owner, role) => {
    await open(owner);
    const choose = button("Choose a " + role);
    await choose.waitFor();
    await uncluttered();
    await choose.focus();
    await page.keyboard.press("Enter");
    const dialog = page.getByRole("dialog");
    const search = dialog.getByLabel("Search reusable logic");
    await search.fill("qualification");
    const tool = dialog
      .locator("button.compose-tile")
      .filter({ hasText: /Tool ·/ });
    assert.equal(await tool.count(), 1);
    await tool.click();
    const field = dialog.getByLabel("Placement name");
    if (role === "step") {
      const modify = dialog.getByLabel("Placement to edit");
      await modify.selectOption({ index: 1 });
      assert.equal(await field.inputValue(), await modify.inputValue());
      await dialog.getByText(/Replacing/).waitFor();
    }
    await field.fill("invalid name");
    assert(await button("Preview placement").isDisabled());
    await field.fill("review_lead");
    await button("Preview placement").click();
    await dialog.getByText(/Untested design preview/).waitFor();
    assert(await dialog.evaluate((el) => el.contains(document.activeElement)));
    assert(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= window.innerWidth + 1,
      ),
    );
    await evidence("reuse-" + role);
    await page.keyboard.press("Escape");
    await dialog.waitFor({ state: "hidden" });
    assert(await choose.evaluate((el) => document.activeElement === el));
  };
  await uncluttered();
  await open("/agents");
  const menu = page.locator(".a360-menu-toggle");
  const workflows = page.locator('a.nav[href="/triggered-workflows"]');
  const workflowTabs = page.getByRole("navigation", { name: "Workflow library" });
  async function openWorkflowLibrary() {
    if (
      (await menu.isVisible()) &&
      (await menu.getAttribute("aria-expanded")) === "false"
    ) {
      await menu.click();
    }
    assert.equal((await workflows.innerText()).trim(), "Triggered Workflows");
    await workflows.click();
    await workflowTabs.locator('a[href="/triggered-workflows"][aria-current="page"]').waitFor();
    assert.equal(new URL(page.url()).pathname, "/triggered-workflows");
    assert.equal(await workflows.getAttribute("aria-current"), "page");
  }
  await openWorkflowLibrary();
  assert.deepEqual(await workflowTabs.getByRole("link").allTextContents(), [
    "Triggered Workflows", "Definitions", "Steps", "Triggers",
  ]);
  await page.locator(".catalog-title").getByRole("button", { name: "Runtime schedules" }).waitFor();
  assert.equal(await page.locator(".collection-tools").getByText("Create new", { exact: true }).count(), 0);
  await workflowTabs.getByRole("link", { name: "Definitions" }).click();
  await workflowTabs.locator('a[href="/workflows"][aria-current="page"]').waitFor();
  assert.equal(await workflows.getAttribute("aria-current"), "page");
  await openWorkflowLibrary();
  await open("/agents");
  const agents = page.locator('a.nav[href="/agents"]');
  const library = page.getByRole("navigation", { name: "Agent library" });
  await library.locator('a[href="/agents"][aria-current="page"]').waitFor();
  assert.deepEqual(await library.getByRole("link").allTextContents(), [
    "Agents",
    "Tools",
  ]);
  assert.equal(await page.locator('a.nav[href="/tools"]').count(), 0);
  await library.getByRole("link", { name: "Tools", exact: true }).click();
  await library.locator('a[href="/tools"][aria-current="page"]').waitFor();
  assert.equal(await agents.getAttribute("aria-current"), "page");
  await page.locator(".search input").first().fill("qualification");
  await page.locator('a[href*="qualify_lead"]').first().click();
  await button("Where used").click();
  assert.equal(await agents.getAttribute("aria-current"), "page");
  assert.equal(new URL(page.url()).pathname, "/tools");
  await page
    .locator(".compose a")
    .filter({ hasText: "Lead Intake" })
    .first()
    .waitFor();
  await uncluttered();
  assert.match(await words(), /Lead Intake/);
  assert.match(await words(), /GTM Bot/);
  assert.match(await words(), /company/);
  await evidence("consumers");
  await page.reload();
  await page
    .locator(".compose a")
    .filter({ hasText: "Lead Intake" })
    .first()
    .waitFor();
  await page
    .locator(".compose a")
    .filter({ hasText: "Lead Intake" })
    .first()
    .click();
  await button("Choose a step").waitFor();
  await page.goBack();
  await page.getByText("GTM Bot", { exact: false }).first().waitFor();
  await open("/agents?component=agent%2Fgtm");
  const tabs = page.getByRole("navigation", { name: "Component details" });
  async function checkInspectionTabs() {
    assert.equal(await tabs.getByRole("button", { name: "Test", exact: true }).count(), 0);
    await tabs.getByRole("button", { name: "Runs", exact: true }).click();
    await page.getByRole("region", { name: "Recent runs" }).waitFor();
    await page.getByLabel("Run status").selectOption("failed");
    await tabs.getByRole("button", { name: "Tests", exact: true }).click();
    await page.getByRole("region", { name: "Automated tests" }).waitFor();
    await page.getByRole("link", { name: "Manage evals" }).waitFor();
    await tabs.getByRole("button", { name: "Settings" }).click();
  }
  await checkInspectionTabs();
  await tabs.getByRole("button", { name: "Settings", pressed: true }).waitFor();
  await page.getByRole("group", { name: "Configure agent" })
    .getByRole("button", { name: /^Surfaces/ }).click();
  await tabs.getByRole("button", { name: "Surfaces", pressed: true }).waitFor();
  const attached = page.locator(".agent-surfaces .attached");
  await attached.getByText("Web", { exact: true }).waitFor();
  await attached.getByText("Slack", { exact: true }).waitFor();
  await button("Configure Web").click();
  const webSetup = page.getByRole("region", { name: "Web setup" });
  await webSetup.getByText(/\/v1\/agents\/gtm\/chat\/stream/).waitFor();
  await button("Configure Slack").click();
  await webSetup.waitFor({ state: "hidden" });
  const slackSetup = page.getByRole("region", { name: "Slack setup" });
  await slackSetup.getByLabel("Transport").selectOption("http");
  await slackSetup.getByLabel(/Public HTTPS origin/).fill("https://events.example.org");
  await button("Preview manifest").click();
  await slackSetup.locator("pre").filter({ hasText: "/v1/slack/slack/agents/gtm/events" }).waitFor();
  await slackSetup.getByLabel("Transport").selectOption("socket");
  await slackSetup.getByLabel(/Public HTTPS origin/).fill("");
  await button("Preview manifest").click();
  const manifest = slackSetup.locator("pre").filter({ hasText: "socket_mode_enabled" });
  await manifest.waitFor();
  const settings = JSON.parse(await manifest.innerText()).settings;
  assert.equal(settings.socket_mode_enabled, true);
  assert.equal(settings.event_subscriptions.request_url, undefined);
  await button("Close Slack").click();
  await slackSetup.waitFor({ state: "hidden" });
  await open("/triggered-workflows");
  await page.locator(".collection-entry a").filter({ hasText: "Daily Capacity" }).first().click();
  await checkInspectionTabs();
  await tabs.getByRole("button", { name: "Graph" }).click();
  await page.locator(".flow-card.loop").getByText("Days Remaining").waitFor();
  for (const label of ["START", "END"]) {
    const marker = page.locator(".flow-card.boundary").getByText(label, { exact: true });
    await marker.click();
    await page.getByRole("region", { name: "Node inspector" })
      .getByRole("heading", { name: label, exact: true }).waitFor();
  }
  for (const label of ["Repeat", "Recheck", "Done"])
    await page.locator(".flow-map").getByText(label, { exact: true }).first().waitFor();
  assert.equal(await page.locator(".workspace-empty").count(), 0);
  await tabs.getByRole("button", { name: "Access" }).click();
  await page.getByText("Execution access").waitFor();
  await use("/agents?component=agent%2Fgtm&tab=references", "tool");
  await open("/workflows?component=workflow%2Fgtm-flow&tab=references");
  await page
    .getByText(/Channel event/)
    .first()
    .waitFor();
  await evidence("routes");
  await button("Check access").click();
  await page.getByText("Execution access").waitFor();
  await evidence("access");
  await open("/mcp-servers");
  await page.getByText(/No MCP Servers available/).waitFor();
  await open("/settings");
  await page.getByRole("link", { name: /Connected Apps/ }).click();
  await page.getByText(/No Connected Apps available/).waitFor();
  await page.goBack();
  await page.getByRole("link", { name: /Diagnostic catalog/ }).click();
  await page.waitForURL(/components/);
  await open("/components?section=components&kind=tool&q=lead");
  await page.getByText("tool/qualify_lead", { exact: true }).last().waitFor();
  await open("/runs");
  await page
    .locator(".run-item, #trace-detail")
    .first()
    .waitFor({ state: "attached" });
  assert.doesNotMatch(await words(), /Open playground|Test message/i);
  await page.emulateMedia({ colorScheme: "dark" });
  await page.setViewportSize({ width: 360, height: 800 });
  await use(
    "/workflows?component=workflow%2Flead-intake&tab=references",
    "step",
  );
  await page.setViewportSize({ width: 1440, height: 940 });
  await page.emulateMedia({ colorScheme: "light" });
  await open("/");
}
// Isolated browser projection exercise. The HTTP authorization path is covered
// separately by registry_http_matches_scoped_sdk_and_masks_hidden_keys.
export async function checkAccess(page, evidence = async () => {}) {
  const base = new URL(page.url());
  assert(
    base.hostname === "127.0.0.1" && !["3000", "3612", ""].includes(base.port),
  );
  let enabled = true,
    revoked = false;
  const account = (key, service, slot, source) => ({
    key,
    service,
    operation: "find",
    resource: "team",
    required: ["read"],
    path: ["workflow/gtm-flow/" + key],
    reasons: ["agent/gtm", "skill/search"],
    status: slot ? "ready" : "checked at run time",
    slot,
    source,
    eligible: slot ? ["primary", "alternate"] : [],
  });
  const rows = [
    account("parent", "connected-app/calendar", "primary", "root"),
    account("nested", "connected-app/calendar", "alternate", "override"),
    account("child", "connected-app/calendar", "alternate", "inherited"),
    account("sibling", "connected-app/calendar", "primary", "inherited"),
  ];
  const shared = account(
    "knowledge",
    "connected-app/knowledge",
    "company",
    "shared",
  );
  shared.eligible = ["company"];
  const personal = account(
    "personal",
    "connected-app/calendar",
    undefined,
    "personal",
  );
  const login = account("login", "mcp-server/search", "server", "shared");
  login.eligible = ["server"];
  const system = {
    workflow: "gtm-flow",
    trigger: "schedule",
    mode: "system",
    target: null,
    access: rows,
    revision: "fixture",
    policy: {
      mode: { system: { principal: "bot" } },
      roots: { "connected-app/calendar": "primary" },
      shared: {},
      selections: [],
    },
  };
  const user = {
    workflow: "gtm-flow",
    trigger: "user-message",
    mode: "user",
    target: "gtm",
    access: [login, shared, personal],
    revision: "fixture",
    policy: {
      mode: "user",
      roots: {},
      shared: { login: "server", knowledge: "company" },
      selections: [],
    },
  };
  const services = [
    {
      key: "connected-app/calendar",
      kind: "app",
      name: "calendar",
      operations: ["list"],
      personalSetup: true,
    },
    {
      key: "mcp-server/search",
      kind: "server",
      name: "search",
      operations: ["find"],
      apps: [{ name: "calendar", operation: "find", scopes: ["read"] }],
      systemSetup: true,
      provisioned: false,
    },
  ];
  const replace = async (route) => {
    const raw = route.request().postData() || "";
    if (!raw.includes('"services"') && !raw.includes('"service-preview"'))
      return route.fallback();
    const response = await route.fetch({
      postData: raw.replace('"service-preview"', '"services"'),
    });
    const data = await response.json();
    if (revoked) {
      rows[1].status = rows[2].status = "assignment unavailable";
    }
    const before = raw.includes("user-message") ? shared : rows[1];
    const after = {
      ...before,
      slot: before === shared ? undefined : "primary",
    };
    data.p.v[0].p.v[0].s = JSON.stringify(
      raw.includes('"service-preview"')
        ? { revision: "fixture", changes: [{ from: before, to: after }] }
        : { services, routes: [system, user], assign: enabled },
    );
    await route.fulfill({ response, json: data });
  };
  await page.route("**/*", replace);
  try {
    const visit = () =>
      page.goto(
        base.origin + "/workflows?component=workflow%2Fgtm-flow&tab=access",
      );
    await visit();
    const need = (key) =>
      page
        .locator(".compose-need")
        .filter({ has: page.getByText(key, { exact: true }) });
    await need("Parent").waitFor();
    assert.match(await need("Child").innerText(), /Inherited · Alternate/);
    assert.match(await need("Sibling").innerText(), /Inherited · Primary/);
    assert.equal(await need("Personal").locator("select").count(), 0);
    for (const name of ["Nested", "Knowledge"]) {
      const panel = need(name);
      await panel.locator("summary").first().click();
      await panel
        .locator("select")
        .selectOption(name === "Nested" ? "root" : "personal");
      await panel.getByText("Preview access change").click();
      await panel.getByText(/Running access is unchanged/).waitFor();
      assert.match(
        await panel.innerText(),
        name === "Knowledge"
          ? /Knowledge · company → Personal/
          : /Nested · alternate → primary/,
      );
      await evidence("policy-" + name);
    }
    enabled = false;
    revoked = true;
    await visit();
    await page
      .getByText(/repair this assignment/)
      .first()
      .waitFor();
    assert.equal(await page.locator(".compose-need select").count(), 0);
    await page.goto(base.origin + "/mcp-servers?component=mcp-server%2Fsearch");
    await page.getByText(/Awaiting connection/).waitFor();
    await evidence("integration");
  } finally {
    await page.unroute("**/*", replace);
  }
}
