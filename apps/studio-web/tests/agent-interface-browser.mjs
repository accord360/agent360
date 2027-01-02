// Run after bun run build. Synthetic sessions, no server or external requests.
import assert from "node:assert/strict";
import { checkAgentDestinations } from "./playground-browser.mjs";
const { chromium } = await import(
  process.env.PLAYWRIGHT_MODULE || "playwright"
);
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
const page = await browser.newPage({ viewport: { width: 1440, height: 940 } });
page.setDefaultTimeout(8000);
const origin = "http://127.0.0.1:41263";
const url = origin + "/agents?component=agent%2Fgtm";
const config = { name: "GTM Bot", max_model_calls: 8 };
const assignment = 'agent-tool/["gtm","echo"]';
const item = {
  kind: "agent",
  key: "agent/gtm",
  id: "gtm",
  name: "GTM Bot",
  references: [assignment],
};
const prompt = {
  kind: "prompt", key: "prompt/gtm", id: "gtm", name: "Instructions", references: [],
};
const app = {
  server: origin,
  application: "fixture",
  release: "local",
  generation: 3,
  workspace: { tenant: "t", project: "p", environment: "sandbox" },
};
let rights = {
  viewer: "publisher",
  edit: true,
  preview: true,
  publish: true,
  execute: true,
  traces: true,
  read: true,
  live_confirmation: true,
  agent_tests: true,
};
let missingBinding = false,
  stale = false,
  partial = false;
const posts = [],
  errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const versions = [3, 2, 1].map((generation) => ({
  generation,
  complete: true,
  release: "fixture",
  config: {
    "agent/gtm": {
      name: "Name " + generation,
      ...(generation === 3 ? { internal: false } : {}),
    },
  },
}));
await page.route("**/*", async (route) => {
  const request = route.request(),
    u = new URL(request.url());
  if (u.origin !== origin) return route.abort();
  if (request.method() === "GET") {
    const file =
      u.pathname.startsWith("/assets/") || u.pathname.endsWith(".svg")
        ? u.pathname
        : "/index.html";
    return route.fulfill({ path: "dist/client" + file });
  }
  const op = u.pathname.split("/").pop(),
    body = request.postDataJSON();
  posts.push(op);
  if (op === "agent-tests" && missingBinding)
    return route.fulfill({
      status: 403,
      json: { error: "Binding unavailable" },
    });

  if (op === "git-open") {
    const path = rights.checkout.paths[body.key][0];
    return route.fulfill({ json: {
      context: rights.checkout, base: "base",
      files: [{ id: "1", owners: [body.key], path, text: "Fixture source" }],
    } });
  }
  const data = {
    "source-files": { files: [{ path: "gtm.rs", content: "Fixture source" }] },
    connections: [],
    catalog: { app, rights, items: [item, prompt], builtins: [] },
    detail:
      body.key === prompt.key
        ? { generation: 3, component: { ...prompt, config: { text: "Running" }, schema: {} } }
        : body.key === assignment
        ? {
            generation: 3,
            component: {
              kind: "agent-tool",
              id: assignment.slice(11),
              config: { enabled: true },
              references: ["tool/echo"],
              schema: {},
            },
            tool_description: "Echo the input",
          }
        : {
            generation: 3,
            component: {
              ...item,
              config,
              schema: {
                properties: {
                  name: { type: "string" },
                  max_model_calls: { type: "integer" },
                },
              },
            },
            default: config,
            reviewed: {
              status: "verified",
              active: { config, effective_limit: 4 },
              candidate: { config: { ...config, max_model_calls: 10 } },
            },
            test_input: "test",
            destinations: [],
          },
    "agent-history": {
      versions: versions.map((v) => ({
        ...v,
        complete: !partial,
        generation: v.generation + (stale ? 1 : 0),
        ...(!partial &&
          v.generation === 3 && {
            published_by_viewer: true,
            published_ms: 1700000000000,
          }),
      })),
    },
    "agent-tests": {
      items: [],
      external: true,
      max_turns: 10,
      plan: {
        identity: {},
        settings: { model: "fixture" },
        provider: "local",
        models: ["fixture"],
        history: 0,
        tools: [],
      },
    },
    runs: {
      runs: [
        {
          id: "run-1",
          workflow: "flow",
          status: "failed",
          generation: 3,
          source: "Web",
          failed_step: "lookup",
        },
      ],
      next: null,
    },
  };
  return route.fulfill({ json: data[op] ?? {} });
});
const nav = page.locator(".agent-nav");
async function visit(name) {
  const picker = nav.locator("select");
  if (await picker.isVisible()) await picker.selectOption(name);
  else await nav.getByRole("button", { name, exact: true }).click();
}
async function verifyPanel() {
  for (const width of [320, 1440]) {
    await page.setViewportSize({ width, height: 940 });
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      await measure();
    }
  }
}
async function measure() {
  const stats = await page.evaluate(() => {
    function rgb(value) {
      const ctx = document.createElement("canvas").getContext("2d");
      ctx.fillStyle = value;
      ctx.fillRect(0, 0, 1, 1);
      return Array.from(ctx.getImageData(0, 0, 1, 1).data);
    }
    const lum = (color) =>
      rgb(color)
        .slice(0, 3)
        .reduce((v, x, i) => {
          x /= 255;
          return (
            v +
            [0.2126, 0.7152, 0.0722][i] *
              (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4)
          );
        }, 0);
    const notes = [
      ...document.querySelectorAll(
        ".agent-view :is(small,.agent-note,.agent-history p,.settings-stages p,.stage-change,.run-summary,.test-library p,.agent-tools p)",
      ),
    ].filter((n) => n.offsetHeight);
    return {
      width: innerWidth,
      scroll: document.documentElement.scrollWidth,
      notes: notes.map((n) => {
        const style = getComputedStyle(n);
        let el = n;
        while (
          el.parentElement &&
          !rgb(getComputedStyle(el).backgroundColor)[3]
        )
          el = el.parentElement;
        const a = lum(style.color),
          b = lum(getComputedStyle(el).backgroundColor);
        return [
          parseFloat(style.fontSize),
          (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05),
          n.innerText.slice(0, 25),
          style.color,
        ];
      }),
    };
  });
  assert(stats.scroll <= stats.width, JSON.stringify(stats));
  assert(
    stats.notes.length &&
      stats.notes.every(([size, ratio]) => size >= 14 && ratio >= 4.5),
    JSON.stringify(stats),
  );
  return stats.notes;
}
try {
  for (const link of [url + "&tab=source", origin + "/?component=agent%2Fgtm#source"]) {
    await page.goto(link);
    await nav.locator('[aria-current="page"]').waitFor();
    assert.equal(await nav.locator("[aria-current]").innerText(), "Settings");
    assert.equal(await nav.locator("optgroup, [role=group]").count(), 0);
    assert.deepEqual(await nav.locator("button").allTextContents(), [
      "Settings", "Instructions", "Tools", "Surfaces", "Playground", "Runs", "Tests", "Versions", "Where used",
    ]);
  }
  await page.goto(url + "&tab=playground");
  await checkAgentDestinations(page);
  await visit("Settings");
  await page.locator(".settings-stages").waitFor();
  await page.locator(".settings-table").focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Shift+Tab");
  assert(
    await page
      .locator(".settings-table")
      .evaluate(
        (el) =>
          el.matches(":focus-visible") &&
          getComputedStyle(el).outlineStyle !== "none",
      ),
  );
  for (const width of [1440, 1024, 720, 360, 320]) {
    await page.setViewportSize({ width, height: 900 });
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      const notes = await measure();
      const compact = nav.getByRole("combobox", { name: "Agent destination" });
      const current = nav.locator("[aria-current]");
      assert.equal(await compact.isVisible(), !(await current.isVisible()));
      if (width <= 720) assert(await compact.isVisible());
      if (width === 1440) assert(await current.isVisible());
      if (await compact.isVisible()) {
        assert.equal(await compact.inputValue(), "Settings");
      } else {
        assert(await current.evaluate(el => getComputedStyle(el).textDecorationLine.includes("underline")));
        assert(await nav.evaluate(el => el.scrollWidth <= el.clientWidth));
      }
      const control = (await compact.isVisible()) ? compact : current;
      await control.focus();
      await page.keyboard.press("Shift+Tab");
      await page.keyboard.press("Tab");
      assert(await control.evaluate(el => el.matches(":focus-visible") &&
        parseFloat(getComputedStyle(el).outlineWidth) >= 2));
      if (width === 320) {
        assert(
          await page
            .locator(".settings-table")
            .evaluate((el) => el.scrollWidth <= el.clientWidth),
        );
        assert(
          await page
            .locator(".settings-table td")
            .first()
            .evaluate((el) =>
              getComputedStyle(el, "::before").content.includes("Build source"),
            ),
        );
      }
      console.log(
        width,
        colorScheme,
        Math.min(...notes.map((n) => n[1])).toFixed(2),
        notes[0][3],
      );
    }
  }
  await page.setViewportSize({ width: 1440, height: 940 });
  await page.evaluate(() => (document.body.style.zoom = "200%"));
  await measure();
  assert(await nav.locator("select").isVisible());
  await page.evaluate(() => (document.body.style.zoom = ""));
  await visit("Tools");
  await page.getByText("Echo the input").waitFor();
  await verifyPanel();
  await visit("Runs");
  await page.getByText(/Failed step lookup/).waitFor();
  await verifyPanel();
  await page.getByLabel("Run source").selectOption("Web");
  await page.getByText(/Source filtering unavailable/).waitFor();
  await page.getByLabel("Run source").selectOption("");
  await page.getByText(/Failed step lookup/).waitFor();
  await visit("Tests");
  await page.getByText(/provider charges/).waitFor();
  await verifyPanel();
  page.once("dialog", (d) => d.dismiss());
  await page.getByRole("button", { name: "Run all" }).click();
  await page.getByText(/Cancelled before execution/).waitFor();
  await visit("Versions");
  await page.locator(".agent-history").waitFor();
  await page
    .locator("section[aria-label='Version differences']")
    .getByText(/Published by you/)
    .waitFor();
  await verifyPanel();
  await page.locator(".agent-history details summary").nth(1).click();
  await page.getByRole("button", { name: "Restore version" }).first().click();
  await page.getByText(/Other agents and earlier/).waitFor();
  await page.getByText(/Removed · internal/).waitFor();
  await verifyPanel();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  stale = true;
  await page.reload();
  await page.getByText(/A newer version is active/).waitFor();
  assert.equal(await page.getByText("Restore version").count(), 0);
  stale = false;
  partial = true;
  await page.reload();
  await page.getByText(/Partial comparison/).waitFor();
  assert.equal(await page.getByText("Restore version").count(), 0);
  assert.equal(await page.getByText(/Published by you/).count(), 0);
  missingBinding = true;
  await page.goto(url + "&tab=playground");
  await page.getByText(/check the agent’s web binding/).waitFor();
  missingBinding = false;
  partial = false;
  await page.goto(url + "&tab=versions");
  await page.locator(".agent-history").waitFor();
  partial = true;
  rights = {
    ...rights,
    viewer: "reader",
    edit: false,
    preview: false,
    publish: false,
    execute: false,
    traces: false,
    agent_tests: false,
  };
  await page.getByRole("button", { name: "Reload", exact: true }).click();
  await page.getByText(/Ask an administrator for edit/).waitFor();
  await page.getByLabel("Compare from").selectOption("1");
  await page.getByLabel("Compare to").selectOption("2");
  await page.getByText("Generation 2 → 1").waitFor();
  assert.equal(await page.getByText(/Published by you/).count(), 0);
  assert.equal(await page.getByText("Restore version").count(), 0);
  await visit("Runs");
  await page.getByText(/administrator for trace/).waitFor();
  await visit("Tests");
  await page.getByText(/administrator for execute/).waitFor();
  await page.goto(url + "&tab=playground");
  await checkAgentDestinations(page, true);
  assert(
    !posts.some((op) =>
      ["test-component", "restore-agent", "publish", "save"].includes(op),
    ),
  );
  rights = { ...rights, linked: true, full_catalog: true, checkout: {
    identity: "fixture", repository: "fixture", commit: "abc", changes: [], directory: ".",
    branch: "main", target: "main", writable: false, settingsGranted: true, paths: {},
  }};
  await page.goto(url + "&review=files");
  await page.locator(".settings-stages").waitFor();
  assert.equal(await page.getByRole("heading", { name: "Developer review" }).count(), 0);
  rights.checkout.paths[prompt.key] = ["gtm.md"];
  await page.reload();
  await page.locator(".settings-stages").waitFor();
  assert.equal(await page.getByText(/Review agent Rust files|Open source review/).count(), 0);
  assert(!posts.includes("git-open"));
  await visit("Instructions");
  await page.getByLabel("Instructions preview").getByText("Fixture source").waitFor();
  await page.getByText(/Running instructions/).waitFor();
  rights.checkout.paths[item.key] = ["gtm.rs"];
  rights.checkout.paths[assignment] = ["tools.rs"];
  rights.checkout.writers = {};
  await page.goto(url + "&tab=source");
  const open = page.getByRole("button", { name: "Review agent Rust files" });
  await open.click();
  const rust = page.getByLabel("Source · gtm.rs");
  await rust.waitFor();
  assert(!(await rust.isEditable()));
  assert.deepEqual(await page.getByLabel("Source component").locator("option").allTextContents(), [item.key, assignment]);
  await visit("Tools");
  await page.getByRole("button", { name: "Open source review" }).click();
  await page.getByLabel("Source · tools.rs").waitFor();
  rights.checkout.writable = true;
  rights.checkout.blocked = { [item.key]: "Stale checkout fixture" };
  await page.goto(url + "&review=files");
  await page.getByText("Stale checkout fixture").waitFor();
  assert(!(await rust.isEditable()));
  delete rights.checkout.blocked;
  await page.reload();
  await rust.fill("unsaved");
  page.once("dialog", d => d.dismiss());
  await visit("Versions");
  assert.equal(await rust.inputValue(), "unsaved");
  page.once("dialog", d => d.accept());
  await page.getByRole("button", { name: "Back to agent settings" }).click();
  await open.waitFor();
  await visit("Versions");
  await page.locator(".agent-history").waitFor();
  rights = { ...rights, linked: false, edit: true, source_sync: true, checkout: undefined };
  await page.goto(url);
  await page.getByText("Review developer files").waitFor();
  assert(!posts.includes("source-files"));
  await page.getByText("Review developer files").click();
  await page.getByText(/Local source .*generation 3/).waitFor();
  assert(!posts.some(op => ["source-save", "git-save", "git-apply", "publish"].includes(op)));
  assert.deepEqual(errors, []);
  console.log("Agent interface checks passed");
} catch (e) {
  console.error(
    errors,
    await page
      .locator("body")
      .innerText()
      .then((t) => t.slice(0, 950)),
    e,
  );
  process.exitCode = 1;
} finally {
  await browser.close();
}
