// Run from apps/studio-web with Node and Playwright (or set PLAYWRIGHT_MODULE to its entry point).
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createServer } from "node:http";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
const { chromium } = await import(
  process.env.PLAYWRIGHT_MODULE || "playwright"
);
const dir = mkdtempSync(join(tmpdir(), "studio-github-"));
const state = (opts = {}) =>
  writeFileSync(
    join(dir, "state"),
    JSON.stringify({ commit: "a".repeat(40), ...opts }),
  );
state();
const api = createServer((req, res) => {
  const key = req.url.split("?")[0].split("/").at(-1);
  res.setHeader("Content-Type", "application/json");
  res.end(
    JSON.stringify(
      {
        capabilities: { version: "v1", read: true, traces: true },
        application: {
          application: "gtm-agents-demo",
          release: "test",
          workspace: {
            environment: "development",
            tenant: "local",
            project: "default",
          },
          generation: 1,
        },
        components: { generation: 1, components: [], total: 0 },
        runs: { runs: [], total: 0 },
      }[key] ?? {},
    ),
  );
});
api.listen(0, "127.0.0.1");
await once(api, "listening");
const port = api.address().port + 1,
  origin = "http://127.0.0.1:" + port;
const vite = spawn(
  process.execPath,
  [
    "--import",
    "./tests/github-oauth-fixture.mjs",
    "node_modules/vite/bin/vite.js",
    "--port",
    String(port),
    "--strictPort",
  ],
  {
    env: {
      PATH: process.env.PATH,
      HOME: process.env.HOME,
      STUDIO_ORIGIN: origin,
      AGENT360_SERVER: "http://127.0.0.1:" + api.address().port,
      AGENT360_SOURCE_HOST: resolve("tests/github-source-fixture.mjs"),
      AGENT360_SOURCE_PROVIDER_FIXTURE: dir,
      AGENT360_SOURCE_APPROVAL_DIR: dir,
      AGENT360_SOURCE_SECRET: "z".repeat(40),
      AGENT360_GITHUB_CONFIG_DIR: dir,
      AGENT360_GITHUB_TENANT: "local",
      AGENT360_GITHUB_HOST: resolve("tests/github-source-fixture.mjs"),
      AGENT360_GITHUB_CLIENT_SECRET: "fixture-secret",
      AGENT360_GITHUB_CLIENT_ID: "test",
    },
    stdio: ["ignore", "ignore", "inherit"],
  },
);
let browser;
try {
  for (let i = 0; i < 100; i++) {
    if (vite.exitCode !== null) throw Error("Vite failed");
    if (
      await fetch(origin)
        .then((r) => r.ok)
        .catch(() => false)
    )
      break;
    await delay(150);
  }
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  const page = await browser.newPage();
  page.setDefaultTimeout(10000);
  const external = [];
  page.on("pageerror", (e) => console.error(e.message));
  await page.route("**/*", (route) => {
    const u = new URL(route.request().url());
    if (u.origin === origin) return route.continue();
    if (
      u.origin === "https://github.com" &&
      u.pathname === "/login/oauth/authorize"
    ) {
      assert.equal(
        u.searchParams.get("redirect_uri"),
        origin + "/auth/github/callback",
      );
      assert.equal(u.searchParams.get("code_challenge_method"), "S256");
      const callback = new URL(u.searchParams.get("redirect_uri"));
      callback.searchParams.set("state", u.searchParams.get("state"));
      callback.searchParams.set("code", "fixture");
      return route.fulfill({
        status: 302,
        headers: { location: callback.href },
      });
    }
    external.push(u.hostname);
    return route.abort();
  });
  const button = (name) => page.getByRole("button", { name, exact: true });
  const wait = (text) =>
    page.getByText(text, { exact: true }).first().waitFor();
  await page.goto(origin + "/connect-project");
  assert.equal(await page.locator("input[type=password]").count(), 0);
  await button("Connect with GitHub").click();
  const input = page.getByLabel("Agent360 project location");
  const url =
    "https://github.com/accord360/agent360/tree/main/apps/examples/gtm-agents";
  await input.fill(url);
  const find = async () => {
    await button("Find project").click();
    await button("Open project").waitFor();
  };
  await find();
  await input.fill(url + "/src");
  assert.equal(await button("Open project").count(), 0);
  await input.fill(url);
  await find();
  state({ commit: "b".repeat(40) });
  await button("Open project").click();
  await page.getByRole("alert").waitFor();
  assert.equal(await button("Open project").count(), 0);
  state();
  await find();
  await button("Open project").click();
  await wait("Source identity");
  const inventory = await page.locator(".source-inventory").innerText();
  await button("Switch project").click();
  for (const [label, value] of [
    ["Provider and installation", "gh"],
    ["Repository", "accord360/agent360"],
    ["Revision", "main"],
  ])
    await page
      .getByLabel(label, { exact: false })
      .filter({ visible: true })
      .first()
      .selectOption(value);
  await button("default · apps/examples/gtm-agents").click();
  await wait("Source identity");
  assert.equal(await page.locator(".source-inventory").innerText(), inventory);
  const calls = readFileSync(join(dir, "calls"), "utf8")
    .trim()
    .split("\n")
    .map(JSON.parse);
  assert(!JSON.stringify(calls).includes("https://"));
  assert(
    calls.every(({ action }) =>
      ["list", "status", "repositories", "refs", "projects", "open"].includes(
        action,
      ),
    ),
  );
  const opens = calls.filter((c) => c.action === "open");
  assert.equal(opens.length, 3);
  assert.deepEqual(opens[1], opens[2]);
  assert.deepEqual(external, []);
  await page.goto(origin);
  await page.locator('[name="token"]').fill("fixture");
  await button("Connect").click();
  const trigger = page.getByRole("button", {
    name: /Source details for accord360/,
  });
  await trigger.waitFor();
  await page.getByRole("link", { name: "Runs & traces" }).first().click();
  await page.waitForURL("**/runs");
  await trigger.waitFor();
  await page.setViewportSize({ width: 375, height: 750 });
  await trigger.focus();
  await page.keyboard.press("Enter");
  await wait("a".repeat(40));
  await wait("Deployed commit");
  await page.evaluate(() =>
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async (value) => {
          window.copied = value;
        },
      },
    }),
  );
  await button("Copy full commit hash").click();
  await wait("Copied");
  assert.equal(await page.evaluate(() => window.copied), "a".repeat(40));
  assert(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  );
  await page.keyboard.press("Escape");
  await page.locator("#studio-source-details").waitFor({ state: "hidden" });
  state({ ttl: 4000 });
  await page.reload();
  await trigger.waitFor();
  await trigger.waitFor({ state: "hidden" });
  await page.locator(".source-connect-link").waitFor();
  state();
  await page.goto(origin + "/connect-project");
  await button("Connect with GitHub").click();
  await input.fill(url);
  await find();
  await button("Open project").click();
  await wait("Source identity");
  await page.goto(origin);
  await trigger.waitFor();
  state({ denied: true });
  await button("Reload").click();
  await trigger.waitFor({ state: "hidden" });
  await page.locator(".source-connect-link").waitFor();
  await page.waitForLoadState("networkidle");
  assert.equal(await trigger.count(), 0);
  await page.goto(origin + "/connect-project");
  await button("Open local repository").waitFor();
  state();
  assert.equal(await page.locator("input[type=password]").count(), 0);
  await button("Connect with GitHub").click();
  await input.fill(url);
  state({ slow: true });
  await button("Find project").click();
  await button("Disconnect").click();
  await button("Open local repository").waitFor();
  await page.waitForLoadState("networkidle");
  assert.equal(await button("Open project").count(), 0);
  state();
  await button("Open local repository").click();
  await button("Continue").click();
  await page.getByText(/Approval pending/).waitFor();
  const command = await page.locator(".github-preview code").innerText();
  execFileSync(
    process.execPath,
    ["approve-source.mjs", command.split(" ").at(-1)],
    { env: { AGENT360_SOURCE_APPROVAL_DIR: dir } },
  );
  await button("Continue").click();
  await page.getByLabel("Provider and installation").selectOption("gh");
  await page.getByLabel("Repository").selectOption("accord360/agent360");
  await page.getByLabel("Revision").selectOption("main");
  await button("default · apps/examples/gtm-agents").click();
  await wait("Source identity");
  assert.equal(await page.locator("input[type=password]").count(), 0);
  console.log(
    "GitHub link, manual parity, stale pin, source header and expiry passed",
  );
} finally {
  await browser?.close();
  vite.kill();
  api.close();
  rmSync(dir, { recursive: true, force: true });
}
