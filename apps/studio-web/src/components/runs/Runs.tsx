import {
  RegistryButton,
  NativeSelectOption,
  NativeSelect,
} from "@accord360/ui";
import { useState, useEffect, useRef } from "react";
import { Button, TextField } from "@accord360/ui";
import { ArrowLeft, ChevronRight, RefreshCw } from "lucide-react";
import type { Rights } from "../../api";
import {
  searchRuns,
  type RunSearch,
  inspectRun,
  runEvents,
  type Run,
  type Trace,
} from "../../api/runs";
import { Link } from "@tanstack/react-router";
import { runViews } from "../../navigation";
import { statuses } from "../../runQuery";
import { ExecutionInspector } from "./ExecutionInspector";
import { RunMetrics, RunSignals, chronological, spanTime } from "./RunSignals";
import "./Runs.css";
import { RunRelease } from "./RunRelease";
import { PinnedSettings } from "../source/SettingsComparison";
import terms from "../../telemetry.json";
export const formatTime = (ms?: number | null) =>
  ms == null
    ? "Time unavailable"
    : new Date(ms).toLocaleString(undefined, {
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
        hour12: false,
      });
export const duration = (ms?: number | null) =>
  ms == null
    ? "—"
    : ms < 1
      ? "<1 ms"
      : ms < 1000
        ? Math.round(ms) + " ms"
        : (ms / 1000).toFixed(2) + " s";
const stage = (name: string) =>
  name.replace("agent360.", "").replaceAll("_", " ");
const hints: Record<string, string> = {
  qualification_guard:
    "The qualification policy substituted a reply. Check the requested task and confirmed lead details.",
  qualification_mismatch:
    "The proposed tool arguments differed from confirmed facts. Review the qualification inputs.",
  qualification_missing:
    "The agent requested missing lead details before calling the model.",
  gemini_unsupported_content:
    "Gemini returned unsupported content. This run did not record a more specific parser reason.",
  gemini_unknown_part:
    "Gemini returned an unrecognized response part. Check provider compatibility.",
  gemini_empty_part:
    "Gemini returned a part without usable content. Check the response format.",
  gemini_malformed_function_call:
    "Gemini reported a malformed function call before tool execution. Compare the declared tool schemas with the model’s supported argument types.",
  gemini_unexpected_tool_call:
    "Gemini reported an unexpected tool call. Check the selected model and tool policy.",
  gemini_finish_other:
    "Gemini returned an unsupported finish reason. Check provider compatibility.",
  rate_limit:
    "The provider rate limited this request. Check quota and retry timing.",
  retry_pending: "Delivery is waiting for its retry window.",
  reconciliation_required: "Check delivery confirmation before retrying.",
  tool_invalid: "The tool rejected the input. Check its registered schema.",
  deadline_exceeded:
    "The execution deadline elapsed. Compare stage durations against the configured timeout.",
  operation_failed:
    "Review the failed attempt and recorded events for this run.",
};
export function Status({ run }: { run: Run }) {
  return (
    <span className="run-badges">
      <span data-state={run.status}>{stage(run.status)}</span>
      {run.diagnostic?.outcome === "fallback" && (
        <span data-state="fallback">Fallback</span>
      )}
      {run.status === "succeeded" && run.diagnostic?.outcome === "failure" && (
        <span data-state="failed">Stage error</span>
      )}
    </span>
  );
}
export function summary(run: Run) {
  const reason = run.diagnostic?.reason ?? run.reason;
  return reason
    ? (hints[reason] ??
        stage(reason) +
          ". Inspect the corresponding operation and recorded events.")
    : undefined;
}
export function Waterfall({ trace }: { trace: Trace }) {
  const [all, setAll] = useState(false);
  const [picked, select] = useState("");
  const spans = [...trace.spans].sort((a, b) =>
    chronological(spanTime(a), spanTime(b)),
  );
  const history = [...(trace.attempts ?? [])].sort((a, b) => a.start - b.start);
  const historical = !spans.length;
  const rows = historical
    ? history.map((a, i) => ({
        id: String(i),
        name: a.node + " · attempt " + a.number,
        start: a.start,
        end: a.end,
        outcome: a.outcome,
        parent: null,
        reason: "",
      }))
    : spans.map((s) => ({
        id: s.context.span_id,
        name: stage(s.operation),
        start: s.started_ms,
        end: s.started_ms + s.duration_seconds * 1000,
        outcome: s.outcome,
        parent: s.parent_span_id,
        reason: s.reason,
        workspace: s.workspace,
      }));
  if (!rows.length)
    return (
      <p>
        No retained spans or timed attempts. Open Events for the recorded
        workflow history.
      </p>
    );
  const start = rows.reduce((n, r) => Math.min(n, r.start), Infinity);
  const width = rows.reduce(
    (n, r) => Math.max(n, (r.end ?? r.start) - start),
    0.01,
  );
  const parents = new Map(rows.map((r) => [r.id, r.parent]));
  const hide = (r: (typeof rows)[number]) =>
    r.outcome === "success" && /^(storage[.]|checkpoint|identity)/.test(r.name);
  const visible =
    all || historical || rows.every(hide) ? rows : rows.filter((r) => !hide(r));
  const active = rows.find((r) => r.id === (picked || trace.diagnostic?.span));
  return (
    <section className="run-waterfall">
      <div className="timing-head">
        <strong>
          {historical ? "Recorded step attempts" : "Trace spans"} ·{" "}
          {visible.length} of {rows.length}
        </strong>
        {!historical && rows.some(hide) && (
          <Button variant="ghost" onClick={() => setAll(!all)}>
            {all ? "Hide routine operations" : "Show all operations"}
          </Button>
        )}
      </div>
      {historical && (
        <p>
          Spans unavailable. These timings come from saved workflow attempts.
        </p>
      )}
      {active && !historical && (
        <div className="span-focus">
          <strong>
            {active.name} · {active.outcome}
          </strong>{" "}
          {active.reason && stage(active.reason)}
          <br />
          Span {active.id} · Parent {active.parent ?? "none"} · +
          {duration(active.start - start)}
          {"workspace" in active && active.workspace && (
            <p>
              {active.workspace.adapter} · {active.workspace.bytes} bytes ·
              Cleanup {active.workspace.cleanup}
              <br />
              Lease {active.workspace.lease} · Operation{" "}
              {active.workspace.operation} · Consumer{" "}
              {active.workspace.consumer}
            </p>
          )}
        </div>
      )}
      <small>
        0 ms <span style={{ float: "right" }}>{duration(width)}</span>
      </small>
      {visible.map((r) => {
        let depth = 0,
          parent = r.parent;
        while (parent && depth < 5 && parents.has(parent)) {
          depth++;
          parent = parents.get(parent) ?? null;
        }
        const elapsed = r.end == null ? null : Math.max(0, r.end - r.start);
        return (
          <button
            className="span-row"
            type="button"
            key={r.id}
            disabled={historical}
            aria-pressed={!historical && active === r}
            onClick={() => select(r.id)}
            title={formatTime(r.start) + " · " + r.outcome}
          >
            <span style={{ paddingLeft: depth * 6 }}>
              {r.name}
              <small>
                {stage(r.outcome)} {r.reason && " · " + stage(r.reason)}
              </small>
            </span>
            <span className="track">
              {elapsed != null && (
                <i
                  data-state={r.outcome}
                  style={{
                    left: ((r.start - start) / width) * 100 + "%",
                    width: (elapsed / width) * 100 + "%",
                  }}
                />
              )}
            </span>
            <small>{duration(elapsed)}</small>
          </button>
        );
      })}
    </section>
  );
}
export function matches(run: Run, filter: string, status: string) {
  return (
    (status === "all" ||
      run.status === status ||
      run.diagnostic?.outcome === status) &&
    [
      run.id,
      run.trace_id,
      run.conversation_id,
      run.workflow,
      run.agent,
      run.source,
      run.status,
      run.failed_step,
      run.reason,
      run.diagnostic?.reason,
      run.diagnostic?.operation,
    ]
      .join(" ")
      .toLowerCase()
      .includes(filter.trim().toLowerCase())
  );
}
const defaults: RunSearch = {
  query: "",
  conversation: "",
  status: "",
  source: "",
  hours: 0,
  order: "newest",
  offset: 0,
  limit: 25,
};

function Choice({
  label,
  value,
  options,
  change,
}: {
  label: string;
  value: number | string;
  options: Record<string, string>;
  change: (value: string) => void;
}) {
  return (
    <NativeSelect
      aria-label={label}
      value={String(value)}
      onChange={(e) => change(e.target.value)}
    >
      {Object.entries(options).map(([key, name]) => (
        <NativeSelectOption key={key} value={key}>
          {name}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  );
}

function RunList({
  filters,
  set,
}: {
  filters: RunSearch;
  set: (value: RunSearch) => void;
}) {
  const [page, show] = useState<Awaited<ReturnType<typeof searchRuns>>>();
  const [error, fail] = useState("");
  const [revision, refresh] = useState(0);
  const { offset, limit } = filters;
  useEffect(() => {
    let current = true;
    fail("");
    show(undefined);
    const timer = setTimeout(
      () => {
        searchRuns(filters)
          .then((data) => {
            if (!current) return;
            if (offset && offset >= data.total) {
              set({
                ...filters,
                offset: Math.max(0, Math.ceil(data.total / limit) - 1) * limit,
              });
            } else show(data);
          })
          .catch(() => {
            if (current)
              fail(
                "Could not load runs. Check the harness connection and refresh.",
              );
          });
      },
      filters.query || filters.conversation ? 250 : 0,
    );
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [filters, revision]);
  function change(patch: Partial<RunSearch>) {
    set({ ...filters, offset: 0, ...patch });
  }
  return (
    <section className="workbench runs-browser" aria-label="Run history">
      <div className="section-title">
        <h1>Runs &amp; traces</h1>
        <Button variant="secondary" onClick={() => refresh(revision + 1)}>
          <RefreshCw size={15} />
          Refresh
        </Button>
      </div>
      <div className="runs-searches">
        <TextField
          type="search"
          aria-label="Search runs"
          maxLength={128}
          value={filters.query}
          placeholder="Search by run, trace, workflow or agent"
          onChange={(e) => change({ query: e.target.value })}
        />
        <TextField
          type="search"
          aria-label="Search conversations"
          maxLength={128}
          value={filters.conversation}
          placeholder="Search conversations by ID or message"
          onChange={(e) => change({ conversation: e.target.value })}
        />
      </div>
      <div className="runs-options">
        <Choice
          label="Run status"
          value={filters.status}
          change={(status) => change({ status })}
          options={{
            "": "All statuses",
            ...Object.fromEntries(
              statuses.map((s) => [s, stage(s[0].toUpperCase() + s.slice(1))]),
            ),
            fallback: "Policy fallbacks",
            failure: "Stage errors",
          }}
        />
        <Choice
          label="Source"
          value={filters.source}
          change={(source) => change({ source })}
          options={{
            "": "All sources",
            Slack: "Slack",
            Web: "Web",
            Workflow: "Workflow",
          }}
        />
        <Choice
          label="Time range"
          value={filters.hours}
          change={(v) => change({ hours: Number(v) })}
          options={{
            0: "All time",
            1: "Last hour",
            24: "Last 24 hours",
            168: "Last 7 days",
            720: "Last 30 days",
          }}
        />
        <Choice
          label="Sort runs"
          value={filters.order}
          change={(order) => change({ order })}
          options={{
            newest: "Newest first",
            oldest: "Oldest first",
            longest: "Longest first",
            shortest: "Shortest first",
            workflow: "Workflow A–Z",
          }}
        />
        <Button variant="ghost" onClick={() => set({ ...defaults })}>
          Reset
        </Button>
      </div>
      {page?.diagnostics_partial && (
        <p role="status">
          Some stored diagnostics are unavailable. Matches by reason or stage
          may be incomplete.
        </p>
      )}
      {error ? (
        <p role="alert">{error}</p>
      ) : !page ? (
        <p role="status">Loading runs…</p>
      ) : !page.total ? (
        <p role="status" className="panel runs-empty">
          No matching runs. Try another search or reset the filters.
        </p>
      ) : (
        <>
          <div className="panel runs-table">
            <div className="runs-grid runs-head" aria-hidden="true">
              <span>Workflow / Run</span>
              <span>Status</span>
              <span>Source / Agent</span>
              <span>Conversation</span>
              <span>Started</span>
              <span>Duration</span>
              <span />
            </div>
            {page.runs.map((r) => (
              <div key={r.id} className="runs-grid runs-record">
                <div>
                  <Link
                    to="/runs/$runId"
                    params={{ runId: r.id }}
                    search={{}}
                    title={r.id}
                  >
                    {r.workflow}
                    <small>{r.id.slice(0, 12)}</small>
                  </Link>
                </div>
                <Status run={r} />
                <div>
                  {r.source ?? "—"}
                  <small>{r.agent ?? r.agents?.join(", ")}</small>
                </div>
                {r.conversation_id ? (
                  <button
                    type="button"
                    title={r.conversation_id}
                    aria-label={"Filter by conversation " + r.conversation_id}
                    onClick={() => change({ conversation: r.conversation_id! })}
                  >
                    {r.conversation_id.slice(0, 10)}…
                  </button>
                ) : (
                  <span>—</span>
                )}
                <div>
                  {formatTime(r.created_ms)}
                  {r.time_from_attempt && <small>First attempt</small>}
                </div>
                <span>{duration(r.duration_ms)}</span>
                <ChevronRight size={16} aria-hidden="true" />
              </div>
            ))}
          </div>
          <div className="runs-pager">
            <small role="status">
              {offset + 1}–{offset + page.runs.length} of{" "}
              {page.total.toLocaleString()} runs
            </small>
            <Choice
              label="Runs per page"
              value={limit}
              options={{
                10: "10 per page",
                25: "25 per page",
                50: "50 per page",
              }}
              change={(v) => change({ limit: Number(v) })}
            />
            <Button
              variant="secondary"
              disabled={!offset}
              onClick={() => change({ offset: offset - limit })}
            >
              Previous
            </Button>
            <Button
              variant="secondary"
              disabled={offset + limit >= page.total}
              onClick={() => change({ offset: offset + limit })}
            >
              Next
            </Button>
          </div>
        </>
      )}
    </section>
  );
}

type RunsProps = {
  rights: Rights;
  initialRun?: string;
  initialFilter?: string;
  tab: string;
  visit: (id?: string, view?: string) => void;
  describe: (title: string) => void;
};
export function Runs(props: RunsProps) {
  const [filters, set] = useState({
    ...defaults,
    query: props.initialFilter ?? "",
  });
  if (!props.rights.traces)
    return <p role="alert">Trace access is required.</p>;
  return props.initialRun ? (
    <RunDetail
      {...props}
      key={props.initialRun}
      initialRun={props.initialRun}
      related={(query) => {
        set({ ...defaults, query });
        props.visit();
      }}
    />
  ) : (
    <RunList filters={filters} set={set} />
  );
}

function RunDetail({
  initialRun,
  rights,
  tab,
  visit,
  describe,
  related,
}: RunsProps & { initialRun: string; related: (id: string) => void }) {
  const [trace, setTrace] = useState<Trace>();
  const [error, fail] = useState("");
  const [pending, loading] = useState(false);
  const seq = useRef(0);
  const retries = useRef(0);
  async function inspect(id: string) {
    const n = ++seq.current;
    fail("");
    loading(true);
    try {
      const next = await inspectRun(id);
      if (n === seq.current) {
        setTrace(next);
        describe(next.workflow + " · " + id.slice(0, 8));
      }
    } catch {
      if (n === seq.current) {
        setTrace(undefined);
        fail(
          "Run unavailable. Check the run ID, trace access and harness connection.",
        );
      }
    } finally {
      if (n === seq.current) loading(false);
    }
  }
  useEffect(() => {
    void inspect(initialRun);
    return () => {
      seq.current++;
    };
  }, [initialRun]);
  useEffect(() => {
    // Batches and indexing can trail the completed PostgreSQL run.
    if (
      !trace ||
      trace.id !== initialRun ||
      !trace.stores ||
      (trace.stores.spans && trace.stores.logs) ||
      !trace.created_ms ||
      Date.now() - trace.created_ms > 120000 ||
      retries.current >= 3
    )
      return;
    const timer = setTimeout(
      () => {
        retries.current++;
        void inspect(trace.id);
      },
      5000 * (retries.current + 1),
    );
    return () => clearTimeout(timer);
  }, [trace, initialRun]);
  useEffect(() => {
    if (!trace || tab !== "Events") return;
    const id = trace.id;
    let stop = false;
    let timer: ReturnType<typeof setTimeout>;
    let cursor = trace.events.at(-1)?.sequence ?? 0;
    async function replay() {
      try {
        const events = await runEvents(id, cursor);
        if (stop) return;
        if (events.length) {
          cursor = events.at(-1)!.sequence;
          setTrace((t) =>
            t?.id === id ? { ...t, events: [...t.events, ...events] } : t,
          );
        }
        if (!/succeeded|failed|cancelled/i.test(trace?.status ?? ""))
          timer = setTimeout(replay, 2500);
      } catch {
        /* Older servers still expose recorded events in the trace response. */
      }
    }
    void replay();
    return () => {
      stop = true;
      clearTimeout(timer);
    };
  }, [trace?.id, tab]);
  return (
    <article className="workbench run-detail" id="trace-detail">
      <div className="run-actions">
        <Button variant="ghost" onClick={() => visit()}>
          <ArrowLeft size={15} />
          All runs
        </Button>
        {trace?.parent && (
          <Button variant="ghost" onClick={() => visit(trace.parent)}>
            Parent run
          </Button>
        )}
        {trace && (
          <Button variant="ghost" onClick={() => related(trace.id)}>
            Related runs
          </Button>
        )}
        <Button
          variant="secondary"
          disabled={pending}
          onClick={() => {
            retries.current = 0;
            void inspect(initialRun);
          }}
        >
          <RefreshCw size={15} />
          Refresh
        </Button>
      </div>
      {error ? (
        <p role="alert">{error}</p>
      ) : !trace ? (
        <p role="status">Loading run…</p>
      ) : (
        <>
          <div className="section-title">
            <h1>{trace.workflow}</h1>
            <Status run={trace} />
          </div>
          <div className="trace-facts">
            <span>
              {formatTime(trace.created_ms)}
              {trace.time_from_attempt && " · first attempt"}
            </span>
            <span>
              {trace.source ?? "Source unknown"}{" "}
              {trace.agent && " · " + trace.agent}
            </span>
            <span title="From recorded start to last completed attempt">
              {duration(trace.duration_ms)} elapsed
            </span>
          </div>
          {summary(trace) && (
            <div
              className="run-issue"
              data-state={trace.diagnostic?.outcome ?? trace.status}
            >
              <strong>
                {[
                  trace.failed_step,
                  trace.diagnostic && stage(trace.diagnostic.operation),
                  stage(trace.diagnostic?.reason ?? trace.reason ?? ""),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </strong>
              <p>{summary(trace)}</p>
            </div>
          )}
          <div className="run-ids">
            <span>
              Run <code>{trace.id}</code>
            </span>
            <span>
              Trace <code>{trace.trace_id ?? "unavailable"}</code>
            </span>
            {trace.conversation_id && (
              <span>
                Conversation <code>{trace.conversation_id}</code>
              </span>
            )}
          </div>
          <details className="run-identifiers">
            <summary>
              Run context · {trace.release} · Generation{" "}
              {trace.generation ?? "unversioned"}
            </summary>
            <RunRelease execution={trace.execution} repo={rights.checkout} />
            <PinnedSettings settings={trace.pinned_settings} />
            {trace.access && (
              <section className="compose-need">
                <h3>Execution access</h3>
                {"unavailable" in trace.access ? (
                  <p>Historical service policy unavailable.</p>
                ) : (
                  <>
                    {trace.access.waiting && (
                      <p role="status">
                        Waiting for a personal connection. The initiating user
                        must connect privately in the original conversation.
                        Contact a project owner if delivery failed.
                      </p>
                    )}
                    <details>
                      <summary>
                        {trace.access.mode === "user"
                          ? "Initiating user"
                          : "Designated system"}{" "}
                        · Recorded policy
                      </summary>
                      {trace.access.assignments.map((a, i) => (
                        <p key={i}>
                          {a.path
                            .map((x) => stage(x.split("/").at(-1)!))
                            .join(" → ")}{" "}
                          · {stage(a.service.split("/")[1])} ·{" "}
                          {stage(a.operation)} · {stage(a.source)}
                        </p>
                      ))}
                    </details>
                  </>
                )}
              </section>
            )}
            {trace.controls?.map((row, i) => (
              <section className="control-progress" key={i}>
                <strong>
                  {row.node}
                  {row.join ? " → " + row.join : ""}
                </strong>
                {row.edge && (
                  <span>
                    Selected {row.edge} → {row.target}
                  </span>
                )}
                {row.total !== undefined && (
                  <span>
                    {row.completed} of {row.total} items completed
                  </span>
                )}
                {row.branches?.map((b) => (
                  <span key={b.id}>
                    {b.id} · {b.status || "Waiting"} · {b.attempts}{" "}
                    {b.attempts === 1 ? "attempt" : "attempts"}
                  </span>
                ))}
              </section>
            ))}
            {trace.messaging && (
              <p>
                {[
                  trace.messaging.audience,
                  trace.messaging.input,
                  trace.messaging.format,
                  trace.messaging.requested,
                  trace.messaging.effective,
                  trace.messaging.reason,
                  ...(trace.messaging.children ?? []).map(
                    (status, i) => "#" + (i + 1) + " " + status,
                  ),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </p>
            )}
          </details>
          <nav className="tabs" aria-label="Run views">
            {Object.values(runViews).map((t) => (
              <RegistryButton
                variant="ghost"
                key={t}
                aria-pressed={tab === t}
                onClick={() => visit(trace.id, t)}
              >
                {t}
              </RegistryButton>
            ))}
          </nav>
          {["Timeline", "Traces", "Logs"].includes(tab) && (
            <div className="store-health">
              {trace.stores ? (
                <>
                  <span>
                    VictoriaTraces ·{" "}
                    {trace.stores.traces
                      ? trace.stores.spans + " spans"
                      : "unavailable"}
                  </span>
                  <span>
                    VictoriaLogs ·{" "}
                    {trace.stores.logs == null
                      ? "unavailable"
                      : trace.stores.logs + " logs"}
                  </span>
                  {(!trace.stores.traces || trace.stores.logs == null) && (
                    <span>Showing available records. Refresh to retry.</span>
                  )}
                </>
              ) : (
                <span>
                  Harness records only ·{" "}
                  {trace.trace_id
                    ? "Victoria stores not configured"
                    : "No trace ID recorded"}
                </span>
              )}
            </div>
          )}
          <div className="panel signal-panel">
            {(tab === "Timeline" || tab === "Logs") && (
              <RunSignals key={tab} trace={trace} logsOnly={tab === "Logs"} />
            )}
            {tab === "Traces" && <Waterfall trace={trace} />}
            {tab === "Metrics" && <RunMetrics trace={trace} />}
            {tab === "Execution" && (
              <>
                <ExecutionInspector flow={trace.flow} />
                {trace.agent && (
                  <ExecutionInspector flow={trace.flow} agent={trace.agent} />
                )}
              </>
            )}
            {tab === "Events" &&
              (trace.events.length ? (
                trace.events.map((e) => (
                  <details key={e.sequence}>
                    <summary>
                      {e.sequence} · {e.step} · {e.status}
                    </summary>
                    <p>
                      {trace.release} · Generation{" "}
                      {trace.generation ?? "unversioned"}
                    </p>
                    {trace.steps?.[e.step] ? (
                      <p>
                        Step version {trace.steps[e.step].version} ·{" "}
                        {trace.steps[e.step].effect} ·{" "}
                        {trace.steps[e.step].references.join(", ")}
                      </p>
                    ) : (
                      <p>Pinned step metadata unavailable.</p>
                    )}
                  </details>
                ))
              ) : (
                <p>No workflow events recorded.</p>
              ))}
          </div>
        </>
      )}
    </article>
  );
}
