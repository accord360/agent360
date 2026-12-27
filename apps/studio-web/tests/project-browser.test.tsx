import { expect, test } from "bun:test";
import {
  createMemoryHistory,
  RouterContextProvider,
} from "@tanstack/react-router";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ProjectList,
  StorageReview,
} from "../src/components/project/ProjectBrowser";
import { getRouter } from "../src/router";
import { projectKinds, type ProjectEntry } from "../src/api/project-components";
import { importTrigger } from "../src/components/source/TypedInputs";
import { initial } from "../src/triggerPlans";
import { studioSearch } from "../src/navigation";

const project: ProjectEntry[] = projectKinds.map((kind) => ({
  kind,
  key: kind + "/test",
  name: "Test " + kind,
  files: [kind + "s/test.rs"],
  owners: kind === "surface" ? [{ key: "agent/test", name: "Owner" }] : [],
  usages:
    kind === "step" ? [{ key: 'step/["flow","test"]', name: "Flow" }] : [],
}));

async function render(path: string, entries?: ProjectEntry[]) {
  const router = getRouter();
  router.update({ history: createMemoryHistory({ initialEntries: [path] }) });
  await router.load();
  const { kind, q, section } = studioSearch(
    router.state.matches.at(-1)!.search,
  );
  return renderToStaticMarkup(
    <RouterContextProvider router={router}>
      <ProjectList
        project={entries}
        section={section}
        kind={kind}
        search={q ?? ""}
      />
    </RouterContextProvider>,
  );
}
test("project overview links to permitted editors, steps and attached agents", async () => {
  const html = await render("/components", project);
  for (const kind of projectKinds)
    expect(html).toContain('id="project-' + kind + '"');
  for (const path of ["agents", "workflows", "steps", "tools"])
    expect(html).toContain('href="/' + path + "?component=");
  expect(html).toContain("tab=surfaces");
  expect(html).toContain("tab=graph");
  expect(html).toContain(">Flow</a>");
  expect(html).not.toContain('href="/surfaces');
});
test("bookmarked group, search and unavailable states are distinct", async () => {
  const filtered = await render("/components?kind=tool&q=test.rs", project);
  expect(filtered).toContain("tools/test.rs");
  expect(filtered).not.toContain("agents/test.rs");
  expect(filtered).toContain("q=test.rs");
  expect(studioSearch({ kind: "prompt" })).toEqual({ kind: "prompt" });
  expect(studioSearch({ kind: "../prompt" })).toEqual({});
  expect(await render("/components?q=absent", project)).toContain(
    "Clear search",
  );
  expect(await render("/components", [])).toContain("No registered");
  expect(await render("/components")).toContain("unavailable");
});

test("resource kinds are discoverable with approved review links and read-only reasons", async () => {
  const entries: ProjectEntry[] = ["skill", "sandbox"].map((kind) => ({
    key: kind + "/inspect",
    kind,
    name: kind,
    files: [kind + "/inspect.json"],
    usages: [],
    owners: [],
    source: true,
    reason: kind === "skill" ? undefined : "No approved source writer",
  }));
  const html = await render("/components", entries);
  expect(html).toContain("project-skill");
  expect(html).toContain("No approved source writer");
  expect(html).toContain("Review source");
  expect(
    await render("/components?kind=sandbox", entries),
  ).not.toContain("project-skill");
});
test("explicit browser import creates only an inert compatible trigger plan", () => {
  const d = {
    kind: "webhook" as const,
    id: "draft",
    name: "Lead audit",
    value: "",
    plan: initial("webhook", "/v1/webhooks/audit"),
  };
  expect(importTrigger(d)).toEqual({
    action: "create",
    kind: "webhook",
    id: "audit",
  });
  expect(
    importTrigger({ ...d, plan: initial("webhook", "/custom") }),
  ).toBeUndefined();
  const plan = initial("cron", "0 0 9 * * *");
  expect(importTrigger({ ...d, kind: "cron", plan })).toEqual({
    action: "create",
    kind: "cron",
    id: "lead-audit",
    expression: "0 0 9 * * *",
  });
  if (plan.kind === "cron")
    expect(
      importTrigger({
        ...d,
        kind: "cron",
        plan: { ...plan, zone: "Asia/Kolkata" },
      }),
    ).toBeUndefined();
});

test("report definitions link to the enabled workflow and its scoped resources", async () => {
  const flow = "workflow/lead-qualification-report";
  const resources = [
    "table/leads",
    "table/lead_qualifications",
    "workspace/lead-reports",
    "sandbox/report-builder",
  ];
  const entries = [flow, ...resources].map((key) => ({
    kind: key.split("/")[0],
    key,
    name: key,
    files: [],
    usages: [],
    owners: [],
    source: true,
    reason: key === flow ? undefined : "Requires review",
    references: key === flow ? resources : [flow],
  }));
  const html = await render("/components", entries);
  for (const label of ["Data tables", "Workspaces", "Sandbox"])
    expect(html).toContain(label);
  const tables = await render("/components?kind=table", entries);
  expect(tables.replaceAll(/%2F/gi, "/")).toContain(
    'href="/workflows?component=' + flow,
  );
  const links = (await render("/components?kind=workflow", entries)).replaceAll(
    /%2F/gi,
    "/",
  );
  for (const key of resources) expect(links).toContain("component=" + key);
});

test("source sections count only authorized definitions and restore scoped filters", async () => {
  const entries: ProjectEntry[] = [
    { ...project[0], section: "components", source: true },
    {
      ...project[0],
      kind: "prompt",
      key: "prompt/test",
      section: "settings",
      source: true,
    },
    {
      ...project[0],
      kind: "fixtures",
      key: "fixtures/test",
      section: "system",
      source: true,
    },
  ];
  const html = await render("/components", entries);
  expect(html).toContain("Authored components <small>1");
  expect(html).not.toContain('id="project-prompt"');
  expect(html).not.toContain("fixtures/test");
  const legacy = await render("/components?kind=prompt&q=test", entries);
  expect(legacy).toContain("prompt/test");
  expect(legacy).toContain("section=settings");
  expect(legacy).toContain("q=test");
  expect(await render("/components?section=system", entries)).toContain(
    "fixtures/test",
  );
  expect(studioSearch({ section: "bogus" })).toEqual({});
});

test("storage review shows portable roles, dependencies and migration impact", () => {
  const descriptor = {
    version: 1,
    writer: null,
    read_only: null,
    dependencies: [],
    files: [],
    schema: null,
    registered: true,
  };
  const source = {
    version: 2 as const,
    project: "coding",
    index_digest: "fixture",
    entries: {
      "storage/primary": {
        ...descriptor,
        schema: {
          properties: {
            roles: { const: { runs: "checkpoints" } },
            adapters: { const: ["sqlite"] },
            artifact_retention_seconds: { const: 300 },
          },
        },
      },
      "workspace/patches": { ...descriptor, dependencies: ["storage/primary"] },
    },
  };
  const html = renderToStaticMarkup(
    <StorageReview sources={source} component="storage/primary" />,
  );
  for (const text of [
    "checkpoints",
    "workspace/patches",
    "300 seconds",
    "migration",
    "source only",
  ])
    expect(html).toContain(text);
});

test("table review lists references and consumers without querying rows", () => {
  const descriptor = {
    version: 1,
    writer: null,
    read_only: null,
    dependencies: [],
    files: [],
    schema: null,
    registered: true,
  };
  const entries = {
    "table/qualifications": {
      ...descriptor,
      dependencies: ["table/leads"],
      schema: { properties: { lead_id: { type: "string" } } },
    },
    "workflow/report": {
      ...descriptor,
      dependencies: ["table/qualifications"],
    },
  };
  const html = renderToStaticMarkup(
    <StorageReview
      sources={{ version: 2, project: "gtm", index_digest: "fixture", entries }}
      component="table/qualifications"
      storage={{ durable: true, ready_tables: ["table/qualifications"] }}
    />,
  );
  for (const key of [
    "Schema verified at startup",
    "table/leads",
    "workflow/report",
    "lead_id",
    "changes no rows",
  ])
    expect(html).toContain(key);
});

test("Sandbox shows only the selected limits and authorized workspace", () => {
  const base = { version: 1, writer: null, read_only: "Protected", files: [], registered: false };
  const sandbox = {
    ...base,
    dependencies: ["workspace/report"],
    schema: { properties: { timeout_ms: { const: 1000 }, network: { const: false } } },
  };
  const workspace = {
    ...base, dependencies: [],
    schema: { properties: { max_input_bytes: { const: 512 }, max_output_bytes: { const: 1024 }, ttl_ms: { const: 900000 } } },
  };
  function inspect(visible: boolean) {
    const entries = { "sandbox/renderer": sandbox, ...(visible ? { "workspace/report": workspace } : {}) };
    return renderToStaticMarkup(
      <StorageReview component="sandbox/renderer"
        sources={{ version: 2, project: "demo", index_digest: "fixture", entries }} />
    );
  }
  const html = inspect(true);
  for (const detail of ["Sandbox", "Disabled", "1000 ms", "512 bytes", "1024 bytes", "900000 ms"])
    expect(html).toContain(detail);
  expect(inspect(false)).not.toContain("512 bytes");
  expect(inspect(false)).toContain("Unavailable");
});

import { Dashboard } from "../src/components/Dashboard";
import type { App, Rights } from "../src/api";
test("everyday GTM home leaves technical definitions in Advanced", () => {
  const items = [
    "agent/gtm",
    "memory-policy/gtm-memory",
    "memory-policy/hr",
    "model-definition/flash",
    "continuation/one",
  ].map((key) => ({
    key,
    id: key.split("/")[1],
    kind: key.split("/")[0],
    path: "src/agent360_src/file.rs",
  }));
  const html = renderToStaticMarkup(
    <Dashboard
      app={{ application: "GTM" } as App}
      rights={{} as Rights}
      items={items}
      inspect={() => {}}
      browse={() => {}}
      open={() => {}}
    />,
  );
  expect(html).toContain("Agents");
  expect(html).not.toMatch(
    /Components|Continuation|Memory policies|Model definitions|agent360_src|Git revision|agent\/gtm|memory-policy/i,
  );
});
test("legacy selections survive typed navigation without importing other fields", () => {
  const q = { component: "step/one", step: "first", tab: "graph", q: "find" };
  expect(studioSearch({ ...q, secret: "omit" })).toEqual(q);
});

import { WorkspaceAccess } from "../src/components/composition/WorkspaceAccess";
import type { App, Rights } from "../src/api";
test("workspace and execution views respect owner, placement and access", async () => {
  const router = getRouter();
  router.update({
    history: createMemoryHistory({ initialEntries: ["/workflows"] }),
  });
  await router.load();
  const selected = "workflow/check";
  const workspace = "workspace/code";
  const sandbox = "sandbox/lint";
  const access = {
    mounts: ["/repo"],
    files: ["read"],
    commands: ["check"],
    skills: [],
  };
  const entries = {
    [selected]: { dependencies: [workspace, sandbox] },
    [workspace]: {
      dependencies: [],
      schema: {
        properties: {
          workspace: {
            const: {
              tools: ["read", "propose_write"],
              mounts: ["/repo", "/reports", "/tmp"].map((path) => ({
                path,
                filesystem: {
                  mode: path === "/repo" ? "read_only" : "review",
                  kind: "memory",
                  max_bytes: 100,
                },
              })),
              lifetime: "run",
              max_requests: 20,
              max_bytes: 300,
              ttl_ms: 10000,
            },
          },
          consumers: {
            const: {
              [selected]: [{ access, step: "lint", sandbox }],
              "agent/secret": [{ access }],
            },
          },
        },
      },
    },
    [sandbox]: {
      dependencies: [workspace],
      schema: {
        properties: {
          sandbox: {
            const: {
              provider: "local",
              timeout_ms: 100,
              view: { kind: "staged", inputs: { input: "/repo/selected.rs" } },
            },
          },
        },
      },
    },
  };
  const render = (rows: unknown, allow = true) =>
    renderToStaticMarkup(
      <RouterContextProvider router={router}>
        <WorkspaceAccess
          app={
            {
              sources: { entries: rows },
              workspace: { environment: "test" },
            } as App
          }
          rights={{ read: true, full_catalog: allow } as Rights}
          selected={selected}
        />
      </RouterContextProvider>,
    );
  const html = render(entries);
  for (const text of [
    "/repo",
    "/reports",
    "/tmp",
    "host permissions",
    "Read only",
    "Review required",
    "Staged inputs · /repo/selected.rs",
    "Visible mounts · /repo",
  ])
    expect(html).toContain(text);
  expect(html).not.toContain("Secret");
  expect(render(entries, false)).not.toContain("/repo");
  expect(render({ [selected]: { dependencies: [] } })).toContain(
    "No workspace attached",
  );
  expect(render({})).toContain("unavailable");
  const limited = { ...entries, [sandbox]: undefined };
  delete (limited as Partial<typeof limited>)[sandbox];
  expect(render(limited)).not.toContain("selected.rs");
});
