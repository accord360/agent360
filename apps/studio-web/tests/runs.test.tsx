import { RunRelease } from "../src/components/runs/RunRelease";
import type { Trace, Execution } from "../src/api/runs";
import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Waterfall, matches, summary } from "../src/components/runs/Runs";
const trace: Trace = {
  workflow: "gtm-flow",
  status: "succeeded",
  id: "test",
  agent: null,
  generation: 1,
  release: "test",
  trace_id: null,
  events: [],
  spans: [],
};
test("timed history is distinct from retained spans", () => {
  expect(renderToStaticMarkup(<Waterfall trace={trace} />)).toContain(
    "No retained spans or timed attempts",
  );
  const html = renderToStaticMarkup(
    <Waterfall
      trace={{
        ...trace,
        attempts: [
          { node: "intake", number: 1, start: 10, end: 25, outcome: "success" },
        ],
      }}
    />,
  );
  expect(html).toContain("Recorded step attempts");
  expect(html).toContain("intake · attempt 1");
  expect(html).not.toContain("Trace spans");
});
test("fallback is searchable separately from workflow failure", () => {
  const run = {
    ...trace,
    diagnostic: {
      operation: "agent360.policy",
      outcome: "fallback",
      reason: "qualification_missing",
      span: "a",
    },
  };
  expect(matches(run, "QUALIFICATION", "fallback")).toBe(true);
  expect(matches(run, "", "failed")).toBe(false);
  expect(matches(run, "", "succeeded")).toBe(true);
  expect(summary(run)).toContain("missing lead details");
});

import { MetricsTable } from "../src/components/HarnessActivity";
test("service metrics distinguish no activity, outages and observed outcomes", () => {
  const window = { status: "ok", seconds: 300, end: 1000 } as const;
  expect(
    renderToStaticMarkup(<MetricsTable data={{ status: "unavailable" }} />),
  ).toContain("unavailable");
  expect(
    renderToStaticMarkup(<MetricsTable data={{ ...window, rows: [] }} />),
  ).toContain("No operation activity");
  const html = renderToStaticMarkup(
    <MetricsTable
      data={{
        ...window,
        rows: [
          {
            operation: "agent360.model",
            outcome: "failure",
            count: 6,
            mean_ms: 45,
          },
        ],
      }}
    />,
  );
  for (const value of ["Last 5 minutes", "model", "failure", "1.2", "45 ms"])
    expect(html).toContain(value);
});
test("run release separates retained revisions, deployment and checkout", () => {
  const execution: Execution = {
    status: "recorded",
    active: { release_id: "new", generation: 2, commit: "b".repeat(40) },
    recorded: {
      release_id: "old",
      generation: 1,
      application: "gtm",
      workspace: {
        tenant: "local",
        project: "gtm",
        environment: "development",
      },
      repository: "org/mono",
      root: ".",
      artifact: "exe",
      manifest: "original",
      settings: "defaults",
      configuration: "effective",
      reviewed: false,
      evidence: {
        commit: "a".repeat(40),
        state: { dirty: { staged: true, unstaged: false, untracked: true } },
      },
    },
    graph: {
      workflow: "workflow/gtm",
      revision: "v1",
      nodes: {
        reply: {
          placement: "gtm/reply",
          revision: "first",
          targets: {
            "step-definition/reply": "shared",
            "agent/gtm": "version",
          },
          inline: false,
        },
      },
      resources: { "table/leads": "schema" },
    },
    sources: { "step-definition/reply": ["src/original.rs"] },
  };
  const repo = {
    repository: "org/mono",
    directory: ".",
    branch: "main",
    commit: "c".repeat(40),
    identity: "test",
    changes: [],
    paths: {},
    writable: false,
    target: "main",
  };
  const html = renderToStaticMarkup(
    <RunRelease execution={execution} repo={repo} />,
  );
  for (const fact of [
    "dirty · staged, untracked",
    "Pending source changes",
    "Historical",
    "gtm/reply",
    "step-definition/reply",
    "agent/gtm",
    "table/leads",
    "src/original.rs",
    "effective",
    repo.commit,
  ])
    expect(html).toContain(fact);
  const hidden = renderToStaticMarkup(
    <RunRelease execution={{ ...execution, sources: null }} />,
  );
  expect(hidden).not.toContain("src/original.rs");
  expect(hidden).toContain("Historical source paths unavailable");
  expect(renderToStaticMarkup(<RunRelease />)).toContain(
    "Recorded release unknown",
  );
});
