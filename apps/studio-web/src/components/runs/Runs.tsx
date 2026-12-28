import { RegistryButton, NativeSelectOption } from "@accord360/ui";
import { useState, useEffect, useRef } from "react";
import { Button, Select, TextField } from "@accord360/ui";
import { RefreshCw } from "lucide-react";
import type { Rights } from "../../api";
import {
  listRuns,
  inspectRun,
  runEvents,
  type Run,
  type Trace,
} from "../../api/runs";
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
  const spans = trace.spans;
  const history = trace.attempts ?? [];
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
        reason: s.reason, workspace:s.workspace,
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
          {"workspace" in active && active.workspace && <p>
            {active.workspace.adapter} · {active.workspace.bytes} bytes · Cleanup {active.workspace.cleanup}
            <br/>Lease {active.workspace.lease} · Operation {active.workspace.operation} · Consumer {active.workspace.consumer}
          </p>}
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
export function Runs({
  rights,
  initialRun,
  initialFilter = "",
  tab,
  visit,
  describe,
}: {
  rights: Rights;
  initialRun?: string;
  initialFilter?: string;
  tab: string;
  visit: (id?: string, view?: string) => void;
  describe: (title: string) => void;
}) {
  const [runs, setRuns] = useState<Run[]>([]),
    [trace, setTrace] = useState<Trace>();
  const [filter, setFilter] = useState(initialFilter);
  const [status, setStatus] = useState("all");
  const [error, setError] = useState("");
  const visible = runs.filter((r) => matches(r, filter, status));
  const seq = useRef(0);
  const retries = useRef(0);
  async function inspect(id: string) {
    const n = ++seq.current;
    const next = await inspectRun(id);
    if (n === seq.current) {
      setTrace(next);
      describe(next.workflow + " · " + id.slice(0, 8));
    }
  }
  const [offset, setOffset] = useState<number>();
  const listSeq = useRef(0);
  async function refresh(base = 0) {
    const count = ++listSeq.current;
    const data = await listRuns(base);
    if (listSeq.current !== count) return;
    setRuns((prev) =>
      base
        ? [...new Map([...prev, ...data.runs].map((r) => [r.id, r])).values()]
        : data.runs,
    );
    setOffset(data.next);
  }
  function fail(e: unknown) {
    setError(e instanceof Error ? e.message : "Request failed");
  }
  useEffect(() => {
    retries.current = 0;
    setTrace(undefined);
    setError("");
    if (rights.traces) {
      void refresh().catch(fail);
      if (initialRun) void inspect(initialRun).catch(fail);
    }
    return () => {
      seq.current++;
      listSeq.current++;
    };
  }, [rights.traces, initialRun]);
  useEffect(() => {
    // Batches and indexing can trail the completed PostgreSQL run.
    if (
      !trace ||
      trace.id !== initialRun ||
      !trace.stores ||
      trace.stores.spans ||
      !trace.created_ms ||
      Date.now() - trace.created_ms > 120000 ||
      retries.current >= 3
    )
      return;
    const timer = setTimeout(
      () => {
        retries.current++;
        void inspect(trace.id).catch(() => {
          /* keep the last authorized snapshot */
        });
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
  useEffect(() => {
    if (initialRun && trace?.id === initialRun)
      document
        .getElementById("trace-detail")
        ?.scrollIntoView({ block: "nearest" });
  }, [trace, initialRun]);
  return (
    <div className="workbench">
      <div className="section-title">
        <h1>Runs &amp; traces</h1>
        <Button
          variant="secondary"
          onClick={() => {
            setError("");
            void refresh().catch(fail);
            if (initialRun) void inspect(initialRun).catch(fail);
          }}
        >
          <RefreshCw size={14} /> Refresh runs
        </Button>
      </div>
      {error && <p role="alert">{error}</p>}
      {rights.traces && (
        <div className="columns run-layout">
          <div className="panel list run-list">
            <div className="run-search">
              <TextField
                aria-label="Filter runs"
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Search workflow, ID or reason"
              />
              <Select
                aria-label="Run status"
                value={status}
                onChange={(e) => setStatus(e.target.value)}
              >
                {Object.entries({
                  all: "All runs",
                  failed: "Failed runs",
                  fallback: "Policy fallbacks",
                  failure: "Stage errors",
                  succeeded: "Succeeded",
                  cancelled: "Cancelled",
                }).map(([value, label]) => (
                  <NativeSelectOption value={value} key={value}>
                    {label}
                  </NativeSelectOption>
                ))}
              </Select>
              <small>
                {visible.length} of {runs.length} loaded
              </small>
            </div>
            {visible.map((r) => (
              <RegistryButton
                variant="ghost"
                key={r.id}
                className="item run-item"
                aria-pressed={initialRun === r.id}
                onClick={() => visit(r.id)}
              >
                <strong>{r.workflow}</strong>
                <Status run={r} />
                <small>
                  {formatTime(r.created_ms)} · {duration(r.duration_ms)}
                </small>
                <small>
                  {r.source ?? "Source unknown"} · {r.agent ?? r.id.slice(0, 8)}{" "}
                  {r.agent && " · " + r.id.slice(0, 8)}
                </small>
                {(r.diagnostic || r.failed_step) && (
                  <small>
                    {r.failed_step ?? stage(r.diagnostic!.operation)} ·{" "}
                    {stage(r.diagnostic?.reason ?? r.reason ?? "failed")}
                  </small>
                )}
              </RegistryButton>
            ))}
            {!visible.length && runs.length > 0 && (
              <p>No matches in the loaded runs.</p>
            )}
            {offset != null && (
              <Button onClick={() => void refresh(offset).catch(fail)}>
                Load more runs
              </Button>
            )}
            {!runs.length && <p>No visible runs yet.</p>}
          </div>
          <section className="panel editor" id="trace-detail">
            {trace ? (
              <>
                <header>
                  <h2>{trace.workflow}</h2>
                  <Status run={trace} />
                </header>
                {trace.access && (
                  <section className="compose-need">
                    <h3>Execution access</h3>
                    {"unavailable" in trace.access ? (
                      <p>Historical service policy unavailable.</p>
                    ) : (
                      <>
                        {trace.access.waiting && (
                          <p role="status">
                            Waiting for a personal connection. The initiating
                            user must connect privately in the original
                            conversation. Contact a project owner if delivery
                            failed.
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
                <details className="run-identifiers">
                  <summary>
                    Run {trace.id.slice(0, 9)} · {trace.release} · Generation{" "}
                    {trace.generation ?? "unversioned"}
                  </summary>
                  <small>
                    Run {trace.id}
                    <br />
                    Trace {trace.trace_id ?? "unavailable"}
                  </small>
                </details>
                <RunRelease
                  execution={trace.execution}
                  repo={rights.checkout}
                />
                <PinnedSettings settings={trace.pinned_settings} />
                {trace.stores && (
                  <small>
                    VictoriaTraces{" "}
                    {trace.stores.traces
                      ? trace.stores.spans
                        ? trace.stores.spans + " spans"
                        : "no indexed spans"
                      : "query unavailable"}{" "}
                    · VictoriaLogs{" "}
                    {trace.stores.logs == null
                      ? "unavailable"
                      : trace.stores.logs + " entries"}{" "}
                  </small>
                )}
                {trace.stores && !trace.stores.spans && (
                  <p>
                    {trace.stores.traces
                      ? "New spans may still be indexing. Older spans may have expired or never been recorded."
                      : "The trace lookup did not complete. Refresh runs to retry."}
                    {trace.spans.length > 0 &&
                      " Showing spans from the harness cache."}
                  </p>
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
                {trace.parent && (
                  <Button onClick={() => visit(trace.parent)}>
                    Parent run {trace.parent}
                  </Button>
                )}
                {runs
                  .filter((r) => r.parent === trace.id)
                  .map((r) => (
                    <Button key={r.id} onClick={() => visit(r.id)}>
                      Child run {r.id}
                    </Button>
                  ))}
                <div className="tabs">
                  {["Waterfall", "Operations", "Events"].map((t) => (
                    <RegistryButton
                      variant="ghost"
                      key={t}
                      aria-pressed={tab === t}
                      onClick={() => visit(trace.id, t)}
                    >
                      {t}
                    </RegistryButton>
                  ))}
                </div>
                {tab === "Waterfall" ? (
                  <Waterfall key={trace.id} trace={trace} />
                ) : tab === "Events" ? (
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
                ) : trace.logs && trace.metrics ? (
                  <>
                    <h3>Selected run · retained spans</h3>
                    {trace.metrics.map((m) => (
                      <p
                        key={JSON.stringify([
                          m.operation,
                          m.outcome,
                          m.trigger,
                        ])}
                      >
                        {m.operation} · {m.outcome} {m.trigger} · {m.count}{" "}
                        calls · {(m.duration_seconds * 1000).toFixed(2)} ms
                        total{" "}
                        {m.exemplar && (
                          <Button
                            variant="ghost"
                            onClick={() =>
                              document
                                .getElementById("span-" + m.exemplar?.span_id)
                                ?.scrollIntoView({ block: "center" })
                            }
                          >
                            Sample span {m.exemplar.span_id}
                          </Button>
                        )}
                      </p>
                    ))}
                    <h3>Lifecycle logs</h3>
                    {trace.logs.length === 0 && (
                      <p>No logs retained for this trace.</p>
                    )}
                    {trace.logs
                      .slice()
                      .sort(
                        (a, b) =>
                          (a.time_ms ?? Date.parse(a.time ?? "")) -
                          (b.time_ms ?? Date.parse(b.time ?? "")),
                      )
                      .map((l) => (
                        <pre id={"span-" + l.span_id} key={l.span_id}>
                          {l.time ??
                            (l.time_ms != null
                              ? new Date(l.time_ms).toISOString()
                              : "Time unavailable")}{" "}
                          · {l.event} · {l.operation} · {l.outcome}{" "}
                          {l.reason && " · " + stage(l.reason)}
                          {"\n"}
                          Run {l.run_id ?? trace.id} · Span {l.span_id}
                        </pre>
                      ))}
                  </>
                ) : (
                  trace.spans.map((s) => (
                    <pre key={s.context.span_id}>
                      {new Date(s.started_ms).toLocaleTimeString()} ·{" "}
                      {s.operation} · {s.outcome}
                    </pre>
                  ))
                )}
              </>
            ) : (
              <p>
                Choose a run to inspect its spans and recorded workflow events.
              </p>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
