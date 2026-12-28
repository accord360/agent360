import { expect, test } from "bun:test";
import { runQuery, pageSize } from "../src/runQuery";
import { builtIn, evaluate, parseCase, testScope } from "../src/evaluations";
import { executionPath, type ExecutionFlow, type Visit } from "../src/execution";
import type { App } from "../src/api";

test("run scopes are encoded exactly and cannot smuggle filter parameters", () => {
  const route = JSON.stringify(["daily&status=failed", null]);
  const params = new URLSearchParams(runQuery({
    action: "runs", key: "route/" + route, id: "capacity-plan", base: pageSize,
    config: { status: "succeeded", since: 20, id: " abc ", unknown: 9 },
  }));
  expect(Object.fromEntries(params)).toEqual({
    limit: String(pageSize), offset: String(pageSize), route, workflow: "capacity-plan",
    status: "succeeded", since: "20", id: "abc",
  });
  expect(runQuery({ action: "runs", key: "agent/gtm" })).toContain("agent=gtm");
  expect(runQuery({ action: "runs", key: "workflow/plan" })).toContain("workflow=plan");
  expect(() => runQuery({ action: "runs", key: "route/unknown" })).toThrow();
  expect(runQuery({ action: "runs" })).toBe("limit=200&offset=0");
});

const visit = (node: string, order: number, ...targets: string[]): Visit =>
  ({ node, order, targets, status: "completed", attempts: [] });
const flow: ExecutionFlow = {
  status: "succeeded",
  graph: {
    start: "choose",
    nodes: ["choose", "repeat", "exit", "other"].map(id => ({
      id, key: id, mode: id === "choose" ? "route" : "end", join: null,
      approval: false, targets: [],
      edges: id === "choose" ? ["repeat", "exit", "other"].map(to => ({ to, label: "" })) : [],
    })),
  },
  visits: [visit("choose", 0, "repeat"), visit("repeat", 1, "choose"),
    visit("choose", 2, "exit"), visit("exit", 3)],
};

test("decisions retain repeat and exit paths without inventing a skipped visit", () => {
  const path = executionPath(flow);
  expect(path.visits.get("choose")?.length).toBe(2);
  expect(path.picked("choose", "repeat")).toBe(true);
  expect(path.picked("choose", "exit")).toBe(true);
  expect(path.picked("choose", "other")).toBe(false);
  expect(path.state("other")).toBe("skipped");
  expect(executionPath({ ...flow, visits: [], status: "running" }).state("exit")).toBe("not reached");
  const selected = { ...visit("choose", 0, "repeat"), edge: "If" };
  const first = executionPath({ ...flow, visits: [selected] });
  expect(first.picked("choose", "repeat", "Else")).toBe(false);
});

test("evals use actual output and recorded execution, and fail closed on missing evidence", () => {
  const report = { output: { a: 1, b: 2 }, flow };
  expect(evaluate({ ...builtIn, rule: "json", expected: '{"b":2,"a":1}' }, report)).toBe(true);
  expect(evaluate({ ...builtIn, rule: "visited", expected: "other" }, report)).toBe(false);
  expect(evaluate({ ...builtIn, rule: "skipped", expected: "other" }, report)).toBe(true);
  expect(() => evaluate({ ...builtIn, rule: "skipped", expected: "typo" }, report)).toThrow();
  expect(() => evaluate({ ...builtIn, rule: "limit", expected: "3" }, report)).toThrow();
  expect(() => evaluate(builtIn, { failed: true, flow })).toThrow();
  const agent = { output: "hello", flow: { visits: [], loops: [{
    agent: "gtm", finish: "completed", iterations: [{
      model: "fixture", attempts: 1, model_ms: 4, replayed: false, cached: false,
      responded: true, requested: 1, tools: [{ name: "echo", succeeded: true, duration_ms: 2 }],
    }],
  }] } };
  expect(evaluate({ ...builtIn, rule: "tool", expected: "echo" }, agent)).toBe(true);
  expect(evaluate({ ...builtIn, rule: "tool", expected: "missing" }, agent)).toBe(false);
  expect(evaluate({ ...builtIn, rule: "limit", expected: "1" }, agent)).toBe(true);
  expect(evaluate({ ...builtIn, rule: "contains", expected: "ell" }, agent)).toBe(true);
});

test("cases preserve text vs JSON and scope storage to the project and viewer", () => {
  const c = { id: "a", name: "demo", evalId: "present", input: "false" };
  expect(parseCase({ ...c, format: "json" })).toBe(false);
  expect(parseCase({ ...c, format: "text" })).toBe("false");
  const app: App = { workspace: { tenant: "t", environment: "dev", project: "p" },
    server: "local", application: "demo", release: "r", generation: 1 };
  expect(testScope(app, "a")).not.toBe(testScope(app, "b"));
  expect(testScope(app, "a")).not.toBe(testScope({ ...app, application: "other" }, "a"));
});
