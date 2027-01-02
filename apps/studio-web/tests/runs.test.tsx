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

import { Evidence } from "../src/components/agents/ReplyEvidence";
import type { Branch, Thread, Turn } from "../src/api/playground";

test("isolated evidence belongs to one reply and keeps unavailable spans distinct", () => {
  const thread = {
    plan: { release: "dev", generation: 9, history: 4, identity: {} },
  } as Thread;
  const turn = {
    prefix: [["previous question", "previous answer"]],
    request: { text: "follow-up" },
  } as Turn;
  const branch = {
    side: "Draft",
    status: "completed",
    settings: { instructions: "private", model: "fixture" },
    events: [{ stage: "mocked", ms: 1 }],
    tools: ["demo"],
    before: { fact: true },
    reason: "fallback recorded",
  } as Branch;
  const html = (trace: boolean, b = branch) =>
    renderToStaticMarkup(
      <Evidence
        expanded
        trace={trace}
        thread={thread}
        branch={b}
        turn={turn}
      />,
    );
  expect(html(true)).toContain("Draft · completed");
  expect(html(true)).toContain("Recorded spans unavailable");
  expect(html(true)).toContain("fallback recorded");
  expect(html(true)).toContain("previous question");
  expect(html(false)).not.toMatch(/previous question|mocked|fact/);
  expect(
    html(true, { ...branch, side: "Published", reason: undefined }),
  ).not.toContain("fallback recorded");
  expect(html(true)).not.toContain("Send test message");
});

import {
  RunSignals,
  RunMetrics,
  timeline,
} from "../src/components/runs/RunSignals";
import { runViewKey, studioSearch } from "../src/navigation";

test("run timeline preserves sub-millisecond chronology across stores, ties and unknown times", () => {
  const sample = { operation: "agent360.tool", outcome: "success" };
  const span = (id: string, us: number) => ({
    ...sample,
    context: { span_id: id },
    parent_span_id: null,
    started_ms: Math.floor(us / 1000),
    started_us: us,
    duration_seconds: 0.001,
  });
  const log = (id: string, time?: string) => ({
    ...sample,
    event: "completed",
    span_id: id,
    time,
  });
  const data: Trace = {
    ...trace,
    spans: [span("a", 1234567), span("b", 1234000)],
    logs: [
      log("z", "bad time"),
      log("a", "1970-01-01T00:00:01.234567001Z"),
      log("b", "1970-01-01T00:00:01.234566999Z"),
      { ...log("d"), time_ms: 1240 },
      { ...log("b"), time_ms: 1234 },
    ],
  };
  expect(timeline(data).map((row) => [row.kind, row.id])).toEqual([
    ["Span", "b"],
    ["Log", "b"],
    ["Log", "b"],
    ["Span", "a"],
    ["Log", "a"],
    ["Log", "d"],
    ["Log", "z"],
  ]);
  const html = renderToStaticMarkup(<RunSignals trace={data} logsOnly />);
  expect(html).toContain("5 logs");
  expect(html).toContain("Unknown time");
  expect(html).toContain("01.234566999Z");
  expect(data.spans[0].context.span_id).toBe("a");
});
test("run measurements survive a service outage and empty logs are explicit", () => {
  const data: Trace = {
    ...trace,
    service_metrics: { status: "unavailable" },
    metrics: [
      {
        operation: "agent360.tool",
        outcome: "success",
        count: 2,
        duration_seconds: 0.042,
      },
    ],
  };
  const html = renderToStaticMarkup(<RunMetrics trace={data} />);
  expect(html).toContain("21 ms");
  expect(html).toContain("VictoriaMetrics unavailable");
  expect(renderToStaticMarkup(<RunSignals trace={data} logsOnly />)).toContain(
    "No logs retained",
  );
  const historical = renderToStaticMarkup(
    <RunMetrics
      trace={{
        ...data,
        service_metrics: { status: "ok", seconds: 300, end: 1000, rows: [] },
      }}
    />,
  );
  expect(historical).not.toContain("Last 5 minutes");
  expect(historical).toContain("No operation activity");
});
test("run links recognize all inspection views and drop private conversation filters", () => {
  for (const view of ["traces", "logs", "metrics", "execution", "events"])
    expect(studioSearch({ view, conversation: "secret" })).toEqual({ view });
  expect(runViewKey("operations")).toBe("metrics");
  expect(runViewKey("waterfall")).toBe("traces");
  expect(runViewKey(undefined)).toBe("timeline");
  expect(runViewKey("constructor")).toBe("timeline");
});

import { spanForest } from "../src/components/runs/Waterfall";
import {
  relative,
  signalOrigin,
  spanTime,
} from "../src/components/runs/RunSignals";

const timedSpan = (id: string, parent: string | null, us: number) => ({
  operation: "agent360.model",
  outcome: "success",
  context: { span_id: id },
  parent_span_id: parent,
  started_us: us,
  started_ms: Math.floor(us / 1000),
  duration_seconds: 0.00035,
});
test("span forest groups children, handles orphans and terminates on cycles", () => {
  const spans = [
    timedSpan("child", "parent", 1100),
    timedSpan("other", null, 1050),
    timedSpan("parent", null, 1000),
    timedSpan("orphan", "gone", 1200),
    timedSpan("a", "b", 1350),
    timedSpan("b", "a", 1400),
  ];
  const rows = spanForest(spans);
  expect(rows.map((r) => [r.span.context.span_id, r.depth])).toEqual([
    ["parent", 0],
    ["child", 1],
    ["other", 0],
    ["orphan", 0],
    ["a", 0],
    ["b", 1],
  ]);
  expect(rows.filter((r) => r.detached).length).toBe(2);
});
test("shared elapsed time ignores later run creation and includes hidden legacy records", () => {
  const span = timedSpan("s", null, 1234567);
  const data = {
    ...trace,
    started_ms: 1523,
    spans: [span],
    logs: [
      {
        span_id: "s",
        time: "1970-01-01T00:00:01.234123Z",
        event: "agent360.signal",
        operation: "agent360.model",
        outcome: "success",
      },
    ],
  };
  expect(relative(spanTime(span), signalOrigin(data))).toBeCloseTo(0.444);
  const html = renderToStaticMarkup(<RunSignals trace={data} />);
  expect(html).toContain("+444 µs");
  expect(html).toContain("1 legacy success log");
  expect(html).not.toContain("−288");
  expect(renderToStaticMarkup(<Waterfall trace={data} />)).toContain("+444 µs");
});
test("inspector renders recorded evidence and only the selected span’s logs", () => {
  const data = {
    ...trace,
    spans: [
      {
        ...timedSpan("s", null, 1000),
        reason: "timeout",
        outcome: "failure",
        events: [
          { name: "agent360.diagnostic", time_us: 1200, reason: "timeout" },
        ],
      },
    ],
    logs: ["s", "other"].map((span_id) => ({
      span_id,
      event: "agent360.application",
      message: span_id === "s" ? "Model request failed" : "Other log",
      severity: "ERROR",
      operation: "agent360.model",
      outcome: "failure",
    })),
  };
  const html = renderToStaticMarkup(<Waterfall trace={data} />);
  for (const text of [
    "Span inspector",
    "timeout",
    "agent360.diagnostic",
    "Model request failed",
    "ERROR",
    "0.00035 s",
  ])
    expect(html).toContain(text);
  expect(html).not.toContain("Other log");
  expect(html).not.toContain("View matching logs");
  const withNavigation = (logs: typeof data.logs) =>
    renderToStaticMarkup(
      <Waterfall trace={{ ...data, logs }} onLogs={() => {}} />,
    );
  expect(withNavigation(data.logs)).toMatch(
    /Correlated logs · 1.*View matching logs.*Model request failed/,
  );
  expect(withNavigation(data.logs.slice(1))).not.toContain(
    "View matching logs",
  );
  expect(renderToStaticMarkup(<RunSignals trace={data} logsOnly />)).toContain(
    "Model request failed",
  );
});

import { criticalChain } from "../src/components/runs/Waterfall";
import { ExchangeView } from "../src/components/runs/Exchange";
import { successRate } from "../src/components/Operations";
test("latest finish estimate excludes overlapping siblings and counts nested intervals once", () => {
  const spans = [
    { ...timedSpan("root", null, 0), duration_seconds: 1 },
    { ...timedSpan("short", "root", 1000), duration_seconds: 0.1 },
    { ...timedSpan("late", "root", 300000), duration_seconds: 0.6 },
  ];
  const chain = criticalChain(spanForest(spans), spanTime(spans[0]));
  expect([...chain.path]).toEqual(["root", "late"]);
  expect(chain.elapsed).toBe(1000);
  expect(
    successRate({
      count: 0,
      failed: 0,
      cancelled: 0,
      succeeded: 0,
      timed: 0,
      p50: null,
      p95: null,
      p99: null,
    }),
  ).toBe("—");
  expect(
    successRate({
      count: 6,
      failed: 1,
      cancelled: 1,
      succeeded: 2,
      timed: 0,
      p50: null,
      p95: null,
      p99: null,
    }),
  ).toBe("50%");
});
test("run exchange links only recorded evidence, with scoped gaps and no inferred plan", () => {
  const current: Trace = {
    ...trace,
    spans: [timedSpan("tool", "s", 1000)],
    flow: {
      visits: [
        {
          node: "answer",
          order: 1,
          status: "completed",
          targets: [],
          attempts: [
            {
              number: 1,
              start: 1,
              outcome: "succeeded",
              loops: [
                {
                  agent: "gtm",
                  finish: "completed",
                  iterations: [
                    {
                      model: "fixture",
                      attempts: 1,
                      model_ms: 12,
                      replayed: false,
                      cached: false,
                      responded: true,
                      requested: 1,
                      tools: [
                        {
                          span_id: "tool",
                          name: "lookup",
                          duration_ms: 4,
                          succeeded: true,
                        },
                      ],
                    },
                  ],
                },
              ],
            },
          ],
        },
      ],
    },
  };
  const html = renderToStaticMarkup(
    <ExchangeView
      trace={current}
      data={{
        question: { ref: "q", text: "Ask <tag>" },
        answer: { ref: "a", text: "Visible answer" },
      }}
      onSpan={() => {}}
    />,
  );
  for (const text of [
    "Ask &lt;tag&gt;",
    "Visible answer",
    "Model turn 1",
    "lookup",
    "Inspect recorded span",
    "No public plan recorded",
  ])
    expect(html).toContain(text);
  const restricted = renderToStaticMarkup(
    <ExchangeView trace={current} data={null} onSpan={() => {}} />,
  );
  expect(restricted).toContain("unavailable");
  expect(restricted).not.toContain("Visible answer");
});
test("Logs keeps a labelled native severity filter with one decorative chevron", () => {
  const logs = renderToStaticMarkup(<RunSignals trace={trace} logsOnly />);
  const select = logs.match(
    /<select [^>]*aria-label="Log severity"[^>]*>.*?<\/select>/,
  )?.[0];
  expect(select).toMatch(
    /<option [^>]*selected=""[^>]*>All severities<\/option>/,
  );
  expect(
    Array.from(
      select!.matchAll(/<option value="([^"]*)"/g),
      (match) => match[1],
    ),
  ).toEqual(["", "ERROR", "WARN", "INFO", "unknown"]);
  expect(logs.match(/data-slot="native-select-icon"/g)).toHaveLength(1);
  expect(logs).toMatch(
    /<svg [^>]*aria-hidden="true"[^>]*data-slot="native-select-icon"/,
  );
  expect(renderToStaticMarkup(<RunSignals trace={trace} />)).not.toContain(
    'aria-label="Log severity"',
  );
});
test("an application log exposes structured action details and a span link", () => {
  const data = {
    ...trace,
    spans: [timedSpan("a", null, 500)],
    logs: [
      {
        span_id: "a",
        operation: "agent360.tool",
        event: "agent360.application",
        severity: "INFO",
        message: "Tool completed",
        outcome: "success",
        activity: { turn: 2, tool: "lookup", call: 1 },
      },
    ],
  };
  const html = renderToStaticMarkup(
    <RunSignals trace={data} logsOnly onSpan={() => {}} />,
  );
  for (const text of [
    "Log severity",
    "lookup",
    "Turn 2",
    "Call 1",
    "Inspect span",
  ])
    expect(html).toContain(text);
});

import {
  publicFields,
  localFields,
  matchesField,
} from "../src/components/runs/SpanAttributes";
import { matchesSpan } from "../src/components/runs/Waterfall";
test("attribute group filter keeps a labelled native select and one decorative chevron", () => {
  const span = timedSpan("root", null, 10);
  const markup = renderToStaticMarkup(
    <Waterfall trace={{ ...trace, spans: [span] }} />,
  );
  const controls = markup
    .split('class="attribute-controls">')[1]
    .split("</button>")[0];
  expect(controls.match(/<select /g)).toHaveLength(1);
  expect(controls).toMatch(
    /<select [^>]*aria-label="Filter attributes by group"/,
  );
  expect(controls).toMatch(
    /<option [^>]*selected=""[^>]*>All groups<\/option>/,
  );
  expect(controls).toContain('value="Context"');
  expect(controls.match(/<svg /g)).toHaveLength(1);
  expect(controls).toMatch(
    /<svg [^>]*aria-hidden="true"[^>]*data-slot="native-select-icon"/,
  );
});
test("attribute filtering preserves false, zero, groups and approved values without indexing resolved text", () => {
  const root = {
    ...timedSpan("root", null, 10),
    operation: "agent360.dispatch",
    trigger: "user_message",
    run_id: trace.id,
    context: { trace_id: "t", span_id: "root" },
    attributes: {
      "span.kind": "internal",
      "otel.scope.name": "agent360",
      error: false,
      "agent360.bytes": 0,
    },
    resource: { "service.name": "test-service" },
    withheld: { span: 2 },
  };
  const reply = {
    ...timedSpan("reply", "root", 20),
    operation: "agent360.reply",
    context: { trace_id: "t", span_id: "reply" },
  };
  const data = { ...trace, trace_id: "t", spans: [root, reply] };
  const exchange = {
    question: { ref: "q", text: "Confidential question" },
    answer: { ref: "a", text: "Separate reply" },
  };
  const fields = publicFields(data, root);
  expect(fields.find((f) => f.key === "agent360.bytes")?.value).toBe("0");
  expect(fields.find((f) => f.key === "error")?.value).toBe("false");
  expect(fields.find((f) => f.key === "otel.scope.name")?.group).toBe("Scope");
  expect(matchesSpan(data, root, "SERVICE.NAME")).toBeTrue();
  expect(matchesSpan(data, root, "Test-Service")).toBeTrue();
  expect(matchesSpan(data, root, "Confidential")).toBeFalse();
  expect(
    localFields(data, root, exchange).rows.some((f) =>
      matchesField(f, "CONFIDENTIAL"),
    ),
  ).toBeTrue();
  expect(localFields(data, reply, exchange).rows.map((f) => f.value)).toEqual([
    "Separate reply",
  ]);
  expect(
    localFields({ ...data, spans: [root, root, reply] }, root, exchange).rows,
  ).toHaveLength(0);
  expect(
    localFields({ ...data, spans: [root, reply, reply] }, reply, exchange).rows,
  ).toHaveLength(0);
  expect(localFields(data, root, null).rows).toHaveLength(0);
  const html = renderToStaticMarkup(
    <Waterfall trace={data} exchange={exchange} />,
  );
  for (const text of [
    "Confidential question",
    "2 attributes withheld",
    "Filter attributes by group",
    "Resize span inspector",
    "Search attributes",
  ])
    expect(html).toContain(text);
  expect(html).not.toContain("Separate reply");
});
test("tool inspection requires exact span and name and retains negative decisions", () => {
  const tool = {
    ...timedSpan("tool", "agent", 20),
    operation: "agent360.tool",
    activity: { tool: "qualify_lead", turn: 1, call: 1 },
  };
  const exchange = {
    details: {
      tool: {
        tool: "qualify_lead",
        input: { seats: 8 },
        output: { qualified: false },
      },
    },
  };
  const run = { ...trace, spans: [tool] };
  expect(localFields(run, tool, exchange).rows.map((f) => f.value)).toEqual([
    "8",
    "false",
  ]);
  expect(
    localFields(run, { ...tool, activity: { tool: "other" } }, exchange).rows,
  ).toHaveLength(0);
  expect(
    localFields(run, { ...tool, context: { span_id: "second" } }, exchange)
      .rows,
  ).toHaveLength(0);
  expect(
    renderToStaticMarkup(<Waterfall trace={run} exchange={exchange} />),
  ).toContain("qualify_lead");
  expect(
    renderToStaticMarkup(<ExchangeView trace={trace} onSpan={() => {}} />),
  ).toContain("Tool activity unavailable");
});

import { keyStepRows } from "../src/components/runs/Waterfall";
test("Key steps filter keeps explicit false hidden and preserves identity under a hidden parent", () => {
  const root = { ...timedSpan("r", null, 10), key_step: true };
  const middle = { ...timedSpan("mid", "r", 11), key_step: false };
  const selected = {
    ...timedSpan("action", "mid", 12),
    key_step: true,
    key_step_source: "legacy" as const,
  };
  const all = spanForest([root, middle, selected]);
  const focused = keyStepRows(all);
  expect(focused.map((r) => r.span.context.span_id)).toEqual(["r", "action"]);
  expect(focused[1].hiddenParent).toBeTrue();
  expect(focused[1].span.parent_span_id).toBe("mid");
  expect(focused[1].depth).toBe(2);
  expect(all.length).toBe(3);
  expect(matchesSpan(trace, middle, "KEY_STEP=false")).toBeTrue();
  expect(
    publicFields(trace, selected).find((f) => f.key === "agent360.key_step")
      ?.group,
  ).toBe("Legacy estimate");
});

import { RunPager } from "../src/components/runs/RunPager";
test("run pagination bounds and page jumps use filtered totals and actual result counts", () => {
  const render = (total: number, limit: number, offset = 0) =>
    renderToStaticMarkup(
      <RunPager
        total={total}
        limit={limit}
        offset={offset}
        count={Math.min(limit, total - offset)}
        onPage={() => {}}
      />,
    );
  expect(render(0, 25)).toBe("");
  expect(render(1, 25)).toContain("1–1 of 1 run");
  const single = render(15, 25);
  expect(single).toContain("Page 1 of 1");
  for (const limit of [10, 25, 50]) {
    const selector = render(15, limit)
      .split('class="pager-size">')[1]
      .split("</span>")[0];
    expect(selector).toContain('<select aria-label="Runs per page"');
    expect(selector.match(/<svg /g)).toHaveLength(1);
    expect(selector).toContain('aria-hidden="true"');
  }
  expect(single.match(/disabled/g)).toHaveLength(2);
  const first = render(15, 10);
  expect(first).toContain("1–10 of 15 runs");
  expect(first.match(/disabled/g)).toHaveLength(1);
  const last = render(15, 10, 10);
  expect(last).toContain("11–15 of 15 runs");
  expect(last).toContain("Page 2 of 2");
  expect(last.match(/disabled/g)).toHaveLength(1);
  const many = render(101, 10, 40);
  expect(many).toContain('aria-label="Go to page"');
  expect(many).toContain('max="11"');
  expect(many).not.toContain("disabled");
});

import { acceptsSource,runContext } from "../src/components/runs/ComponentRuns";
import { runQuery } from "../src/runQuery";
test("reject missing or stale source acknowledgements, allow empty matches and clearing",()=>{
 const page={next:null,runs:[{...trace,source:"Web"}]};
 expect(acceptsSource("Web",page)).toBe(false);
 expect(acceptsSource("Slack",{...page,applied_source:"Slack"})).toBe(false);
 expect(acceptsSource("Slack",{...page,applied_source:"Web"})).toBe(false);
 expect(acceptsSource("Web",{...page,applied_source:"Web",runs:[]})).toBe(true);
 expect(acceptsSource("",page)).toBe(true);
 const query=(source:string)=>runQuery({action:"runs",key:"agent/a",config:{id:"abc",source}});
 expect(query("Web")).toContain("source=Web");
 expect(query("")).toContain("id=abc");
 expect(query("")).not.toContain("source=");
});
test("summary uses safe failure evidence only",()=>{
 const run={...trace,status:"failed",output:"untrusted payload"};
 expect(runContext(run)).toContain("Failure details unavailable");
 expect(runContext({...run,failed_step:"lookup"})).toContain("Failed step lookup");
 expect(runContext({...run,reason:"deadline_exceeded"})).not.toContain(run.output);
});
