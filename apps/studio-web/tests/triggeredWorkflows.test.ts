import { expect, test } from "bun:test";
import type { Detail, Item } from "../src/api";
import { graphForTrigger, triggeredWorkflows } from "../src/triggeredWorkflows";
const rows: Item[] = [];
const details = new Map<string, Detail>();
function add(
  kind: string,
  id: string,
  references: string[] = [],
  type?: string,
) {
  const key = kind + "/" + id;
  rows.push({ kind, id, key });
  details.set(key, {
    generation: 1,
    component: { kind, id, references, config: { kind: type }, schema: {} },
  });
}
add("workflow", "gtm-flow");
add("workflow", "hr-flow");
add("agent", "gtm");
add("agent", "hr");
add("trigger", "user-message", [], "message");
add("trigger", "gtm-webhook", [], "webhook");
add("trigger", "daily", [], "cron");
add("trigger", "unbound", [], "webhook");
add("route", "gtm", ["trigger/user-message", "agent/gtm", "workflow/gtm-flow"]);
add("route", "hr", ["trigger/user-message", "agent/hr", "workflow/hr-flow"]);
add("route", "hook", ["trigger/gtm-webhook", "workflow/gtm-flow"]);
add("route", "daily", ["trigger/daily", "workflow/hr-flow"]);
const read = async (i: Item) => details.get(i.key)!;
test("distinct registered routes share the real destination and include internal chat", async () => {
  const result = await triggeredWorkflows(rows, 1, read);
  expect(result).toHaveLength(4);
  expect(
    result
      .filter((i) => i.destination === "workflow/gtm-flow")
      .map((i) => i.name),
  ).toEqual(["GTM Webhook → GTM Flow", "User Message → GTM Flow"]);
  expect(result.find((i) => i.key === "route/hr")?.name).toBe(
    "User Message → HR Flow",
  );
  expect(result.find((i) => i.key === "route/daily")?.caption).toContain(
    "Cron",
  );
});
test("missing grants and stale generations do not manufacture bindings", async () => {
  const limited = rows.filter(
    (i) => !["agent/hr", "workflow/gtm-flow", "trigger/daily"].includes(i.key),
  );
  expect(await triggeredWorkflows(limited, 1, read)).toEqual([]);
  await expect(triggeredWorkflows(rows, 2, read)).rejects.toMatchObject({
    status: 409,
  });
});

test("definition and binding views never leak sibling triggers", async () => {
  const routes = await triggeredWorkflows(rows, 1, read);
  const graph = {
    start: "first",
    nodes: [],
    entries: [
      { name: "user-message", kind: "message" as const },
      { name: "gtm-webhook", kind: "webhook" as const },
    ],
  };
  expect(graphForTrigger(graph).entries).toEqual([]);
  for (const route of routes.filter(
    (r) => r.destination === "workflow/gtm-flow",
  )) {
    const selected = rows.find((i) => i.key === route.trigger)!;
    const view = graphForTrigger(graph, selected);
    expect(view.entries?.map((e) => e.name)).toEqual([selected.id]);
    expect(view.nodes).toBe(graph.nodes);
    expect(view.start).toBe("first");
  }
  expect(graph.entries).toHaveLength(2);
});

import { detailTabs, libraries, studioSearch, workflowViews } from "../src/navigation";

test("detail pages start with Settings and group configuration before tests and history", () => {
  const enabled = { instructions: true, playground: true, source: true };
  const shared = ["Runs", "Tests", "Versions", "References", "Source"];
  expect(detailTabs("agent", enabled)).toEqual([
    "Settings", "Instructions", "Tools", "Surfaces", "Playground", ...shared,
  ]);
  expect(detailTabs("workflow", enabled)).toEqual(["Settings", "Graph", "Access", ...shared]);
  expect(detailTabs("route", enabled)).toEqual(["Settings", "Graph", "Access", "Runs", "Tests"]);
  expect(detailTabs("trigger", enabled)).toEqual(["Settings"]);
  expect(detailTabs("agent")).toEqual([
    "Settings", "Tools", "Surfaces", "Runs", "Tests", "Versions", "References",
  ]);
  for (const kind of ["route", "agent", "workflow"]) {
    expect(detailTabs(kind)).not.toContain("Test");
    expect(studioSearch({ component: kind + "/a", tab: "test" }).tab).toBe("tests");
  }
  expect(detailTabs("step")).toContain("Test");
  expect(studioSearch({ component: "tool/a", tab: "test" }).tab).toBe("test");
});

test("the sidebar opens each library on its default tab", () => {
  expect(libraries.map(({ views }) => views[0])).toEqual([
    { path: "/agents", title: "Agents" },
    { path: "/triggered-workflows", title: "Triggered Workflows" },
  ]);
});
test("bindings keep their bookmark and are separate from definitions", async () => {
  expect(workflowViews.map((v) => v.path)).toEqual([
    "/triggered-workflows",
    "/workflows",
    "/steps",
    "/triggers",
  ]);
  expect(
    (await triggeredWorkflows(rows, 1, read)).filter(
      (r) => r.destination === "workflow/gtm-flow",
    ),
  ).toHaveLength(2);
});
