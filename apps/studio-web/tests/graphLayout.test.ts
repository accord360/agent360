import { expect, test } from "bun:test";
import ELK from "elkjs/lib/elk.bundled.js";
import type { Step } from "../src/components/workflows/WorkflowView";
import { executionPath } from "../src/execution";
import {
  branchLayout, dailySchedule, diagram, height, sequenceLayout, width,
} from "../src/components/workflows/graphLayout";

function step(id: string, ...targets: string[]): Step {
  const mode = targets.length > 1 ? "route" : targets.length ? "next" : "end";
  return {
    id, key: "step/" + id, targets: [], mode, join: null, approval: false,
    edges: targets.map((to) => ({ to, label: mode === "route" ? to : "" })),
  };
}

const boundaries = {
  start: { id: "sdk.start", definition: "sdk.start", name: "START" },
  end: { id: "sdk.end", definition: "sdk.end", name: "END" },
  entry: "first", exits: ["last"],
};

test("the trigger precedes the SDK boundaries without modifying executable steps", () => {
  const nodes = [step("first", "last"), step("last")];
  const graph = diagram({
    start: "first", boundaries, nodes,
    entries: [{ kind: "cron", name: "daily", value: "0 0 9 * * *" }],
  });
  expect(graph.steps.map(s => s.id)).toEqual([
    "trigger:daily", "sdk.start", "first", "last", "sdk.end",
  ]);
  expect(graph.steps.filter(s => s.boundary).map(s => s.boundary?.name))
    .toEqual(["START", "END"]);
  expect(sequenceLayout(graph)?.routes.size).toBe(4);
  expect(nodes).toEqual([step("first", "last"), step("last")]);
});

test("only the recorded outer exit connects to END on a successful run", () => {
  const graph = {
    start: "choose",
    boundaries: { ...boundaries, entry: "choose", exits: ["accept", "reject"] },
    nodes: [step("choose", "accept", "reject"), step("accept"), step("reject")],
  };
  expect(diagram(graph).links.filter(link => link.target === "sdk.end").map(link => link.source))
    .toEqual(["accept", "reject"]);
  const visits = [
    { order: 1, node: "choose", status: "succeeded", targets: ["accept"], attempts: [] },
    { order: 2, node: "accept", status: "succeeded", targets: [], attempts: [] },
  ];
  const run = executionPath({ status: "succeeded", graph, visits, exit: "accept", started_ms: 10, ended_ms: 22 });
  expect(run.picked("sdk.start", "choose")).toBe(true);
  expect(run.picked("accept", "sdk.end")).toBe(true);
  expect(run.picked("reject", "sdk.end")).toBe(false);
  expect(run.state("sdk.end")).toBe("succeeded");
  const queued = executionPath({ status: "queued", graph, visits: [] });
  expect(queued.state("sdk.start")).toBe("queued");
  expect(queued.state("sdk.end")).toBe("pending");
  expect(queued.picked("sdk.start", "choose")).toBe(false);
  const failed = executionPath({ status: "failed", graph, visits: visits.slice(0, 1) });
  expect(failed.state("sdk.end")).toBe("failed");
  expect(failed.picked("accept", "sdk.end")).toBe(false);
});

test("the loop and return use separate lanes and the exit stays on the main path", () => {
  const graph = diagram({
    entries: [{ kind: "cron", name: "daily-capacity", value: "0 0 9 * * *" }],
    start: "planning-window",
    nodes: [
      step("days-remaining", "total-capacity", "estimate-day"),
      step("estimate-day", "days-remaining"),
      step("planning-window", "days-remaining"),
      step("total-capacity"),
    ],
  });
  expect(graph.steps.map((s) => s.id)).toEqual([
    "trigger:daily-capacity", "planning-window", "days-remaining", "estimate-day", "total-capacity",
  ]);
  const layout = sequenceLayout(graph)!;
  const decision = layout.positions.get("days-remaining")!;
  const body = layout.positions.get("estimate-day")!;
  const end = layout.positions.get("total-capacity")!;
  expect(body.y).toBe(decision.y);
  expect(body.x).toBeGreaterThan(decision.x + width);
  expect(end.x).toBe(decision.x);
  expect(end.y).toBeGreaterThan(decision.y + height);
  expect(layout.routes.size).toBe(5);
  const path = (name: string) => layout.routes.get(graph.links.find((e) => e.label === name)!.id)!;
  const forward = path("Repeat").points;
  const back = path("Recheck").points;
  expect(forward[0].x).toBeLessThan(forward[1].x);
  expect(back[0].x).toBeGreaterThan(back[1].x);
  expect(forward[0].y).toBeLessThan(back[0].y);
  expect(path("Done").points[1]).toEqual({ x: end.x + width / 2, y: end.y });
});

test("partial topology keeps hidden targets and loop hints out of the inspector", () => {
  const graph = diagram({
    start: "choose",
    nodes: [step("choose", "hidden", "done"), step("done")],
  });
  expect(graph.loops.size).toBe(0);
  expect(graph.links.map((e) => e.target)).toEqual(["done"]);
  expect(graph.outgoing.get("choose")?.[0].label).toBe("");
  expect(sequenceLayout(graph)?.routes.size).toBe(1);
});

test("forks keep conditions, routed bends and label positions through a join", async () => {
  const choice = step("check", "reject", "accept");
  choice.edges[0].label = "Else";
  choice.edges[1].label = "If complete";
  const graph = diagram({
    start: choice.id,
    nodes: [choice, step("accept", "join"), step("reject", "join"), step("join")],
  });
  expect(sequenceLayout(graph)).toBeUndefined();
  // The bundled test engine runs inline. Only the browser uses a real Worker.
  const layout = await branchLayout(graph, new ELK());
  expect(layout.routes.size).toBe(4);
  expect(graph.links.filter((link) => link.label).map((link) => link.label))
    .toEqual(["Else", "If complete"]);
  for (const link of graph.links) {
    const route = layout.routes.get(link.id)!;
    if (link.label) expect(route.label).toBeDefined();
    for (let i = 1; i < route.points.length; i++) {
      const a = route.points[i - 1], b = route.points[i];
      expect(a.x === b.x || a.y === b.y).toBe(true);
    }
  }
});

test("For Each labels collection and keeps the definition free of trigger nodes", () => {
  const each = step("each", "transform");
  each.mode = "for_each";
  each.edges[0].label = "Each item";
  each.iteration = { items: { kind: "list" }, concurrency: 2, collect_errors: false };
  each.join = "finish";
  const graph = diagram({
    start: "each", nodes: [each, step("transform", "finish"), step("finish")],
  });
  expect(graph.links.map((link) => link.label)).toEqual(["Each item", "Collect"]);
  expect(graph.steps.some((s) => s.entry)).toBe(false);
});

test("only a simple daily UTC schedule gets a human-readable time", () => {
  expect(dailySchedule("0 0 9 * * *")).toBe("Daily at 09:00 UTC");
  expect(dailySchedule("0 15 18 * * *")).toBe("Daily at 18:15 UTC");
  expect(dailySchedule("0 0 9 * * MON")).toBeUndefined();
  expect(dailySchedule("0 0 25 * * *")).toBeUndefined();
});
