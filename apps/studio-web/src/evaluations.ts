import type { App } from "./api";
import type { ExecutionFlow } from "./execution";
import { executionPath } from "./execution";

export const rules = {
  present: "Returns a non-empty result",
  equals: "Text equals",
  contains: "Text contains",
  json: "JSON equals",
  visited: "Workflow visited step ID",
  skipped: "Workflow skipped step ID",
  tool: "Agent used tool successfully",
  limit: "Agent iterations at most",
};
export type Evaluation = {
  id: string;
  name: string;
  rule: keyof typeof rules;
  expected: string;
};
export type Case = {
  id: string;
  name: string;
  format: "text" | "json";
  input: string;
  evalId: string;
};
export type Report = { tested_generation?: number; output?: unknown; failed?: boolean; flow?: ExecutionFlow };
export const builtIn: Evaluation = {
  id: "present", name: rules.present, rule: "present", expected: "",
};

export function testScope(app: App, viewer?: string) {
  const { tenant, project, environment } = app.workspace;
  return JSON.stringify([app.server, tenant, project, environment, app.application, viewer]);
}

export function parseCase(value: Case) {
  if (!value.input.trim()) throw Error("Enter test input.");
  const input = value.format === "json" ? JSON.parse(value.input) : value.input;
  if (new TextEncoder().encode(JSON.stringify(input)).length > 16384)
    throw Error("Inputs must fit in 16 KiB.");
  return input;
}

export function validateEval(value: Evaluation) {
  if (!value.name.trim()) return "Enter an eval name.";
  if (value.rule !== "present" && !value.expected.trim()) return "Enter the expected value.";
  if (value.rule === "limit" && !/^[1-9]\d{0,5}$/.test(value.expected))
    return "Enter a positive iteration limit.";
  if (value.rule === "json") {
    try { JSON.parse(value.expected); }
    catch { return "Expected value must be valid JSON."; }
  }
}

function identical(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object" ||
      Array.isArray(a) !== Array.isArray(b)) return false;
  return Object.keys(a).length === Object.keys(b).length &&
    Object.entries(a).every(([k, v]) =>
      Object.hasOwn(b, k) && identical(v, (b as Record<string, unknown>)[k]));
}

export function evaluate({ rule, expected }: Evaluation, { output, flow, failed }: Report) {
  if (failed || output === undefined) throw Error("Execution failed. Inspect the recorded activity.");
  switch (rule) {
    case "present":
      if (typeof output === "string") return !!output.trim();
      if (output && typeof output === "object") return Object.keys(output).length > 0;
      return output != null;
    case "equals": return output === expected;
    case "contains": return typeof output === "string" && output.includes(expected);
    case "json": return identical(output, JSON.parse(expected));
    case "visited":
    case "skipped": {
      if (!flow?.graph) throw Error("No recorded graph for this test.");
      if (!flow.graph.nodes.some(n => n.id === expected))
        throw Error("Unknown step ID in the eval.");
      const path = executionPath(flow);
      return rule === "visited" ? path.visits.has(expected) : path.state(expected) === "skipped";
    }
    case "tool":
    case "limit": {
      const turns = flow?.loops?.flatMap(loop => loop.iterations);
      if (!turns?.length) throw Error("No agent loop recorded for this test.");
      return rule === "limit" ? turns.length <= Number(expected) :
        turns.some(t => t.tools.some(tool => tool.name === expected && tool.succeeded));
    }
  }
}

export function available(rule: Evaluation["rule"], agent: boolean) {
  return agent ? rule !== "visited" && rule !== "skipped" : rule !== "tool" && rule !== "limit";
}
