import { RegistryButton, NativeSelectOption } from "@accord360/ui";
import { useState, useEffect, useRef } from "react";
import { Button, Select, TextField } from "@accord360/ui";
import { ArrowRight, RotateCcw } from "lucide-react";
import { api, type Item, type Rights } from "./api";
import terms from "./telemetry.json";
export type Run = {
  created_ms?: number;
  trace_id?: string | null;
  id: string;
  status: string;
  workflow: string;
  agent: string | null;
  generation: number;
  release: string;
  parent?: string;
};
type Span = {
  context: { span_id: string };
  parent_span_id: string | null;
  operation: string;
  outcome: string;
  started_ms: number;
  duration_seconds: number;
};
type Trace = Run & {
  controls?: {
    node: string;
    status: string;
    edge?: string;
    target?: string;
    total?: number;
    completed?: number;
    join?: string;
    branches?: { id: string; status?: string; attempts: number }[];
  }[];
  messaging?: {
    audience: string;
    input?: string;
    format?: string;
    requested?: string;
    effective?: string;
    reason?: string;
    children?: string[];
  };
  trace_id: string | null;
  spans: Span[];
  steps?: Record<
    string,
    { version: string; references: string[]; effect: string }
  >;
  logs?: Array<{
    time_ms: number;
    event: string;
    span_id: string;
    run_id?: string;
    operation: string;
    outcome: string;
  }>;
  metrics?: Array<{
    exemplar?: { span_id: string };
    operation: string;
    outcome: string;
    trigger?: string;
    count: number;
    duration_seconds: number;
  }>;
  events: Array<{ sequence: number; step: string; status: string }>;
};
function Waterfall({ spans }: { spans: Span[] }) {
  if (!spans.length)
    return (
      <p>
        No spans retained. Recording may be disabled or the trace may have
        expired.
      </p>
    );
  const start = Math.min(...spans.map((s) => s.started_ms));
  const width = Math.max(
    0.01,
    ...spans.map((s) => s.started_ms - start + s.duration_seconds * 1000),
  );
  const parents = new Map(
    spans.map((s) => [s.context.span_id, s.parent_span_id]),
  );
  function depth(s: Span) {
    let n = 0;
    let id = s.parent_span_id;
    while (id && n < 8) {
      n++;
      id = parents.get(id) ?? null;
    }
    return n;
  }
  return (
    <div className="waterfall">
      <small>
        0 ms <span style={{ float: "right" }}>{width.toFixed(2)} ms</span>
      </small>
      {spans.map((s) => (
        <div
          key={s.context.span_id}
          className="span-row"
          title={s.operation + " · " + s.context.span_id}
        >
          <span style={{ paddingLeft: depth(s) * 7 }}>
            {s.operation.replace("agent360.", "")}
          </span>
          <div className="track">
            <i
              style={{
                left: ((s.started_ms - start) / width) * 100 + "%",
                width: (s.duration_seconds * 100000) / width + "%",
                background:
                  s.outcome === terms.outcome.FAILURE
                    ? "var(--a360-danger)"
                    : "var(--a360-accent)",
              }}
            />
          </div>
          <small>{(s.duration_seconds * 1000).toFixed(2)} ms</small>
        </div>
      ))}
    </div>
  );
}
export function Runs({
  items,
  rights,
  initialRun,
  tab,
  visit,
  describe,
}: {
  items: Item[];
  rights: Rights;
  initialRun?: string;
  tab: string;
  visit: (id?: string, view?: string) => void;
  describe: (title: string) => void;
}) {
  const agents = items.filter((i) => i.kind === "agent" && !i.internal);
  const [agent, setAgent] = useState(agents[0]?.id || "");
  const [thread, setThread] = useState(() => crypto.randomUUID());
  const [runs, setRuns] = useState<Run[]>([]),
    [trace, setTrace] = useState<Trace>();
  const [question, setQuestion] = useState(""),
    [answer, setAnswer] = useState(""),
    [filter, setFilter] = useState("");
  const [error, setError] = useState(""),
    [pending, setPending] = useState(false);
  const seq = useRef(0);
  async function inspect(id: string) {
    const n = ++seq.current;
    const next = await api<Trace>({ action: "trace", id });
    if (n === seq.current) {
      setTrace(next);
      describe(next.workflow + " · " + id.slice(0, 8));
    }
  }
  const [offset, setOffset] = useState<number>();
  const listSeq = useRef(0);
  async function refresh(base = 0) {
    const count = ++listSeq.current;
    const data = await api<{ runs: Run[]; next?: number }>({
      action: "runs",
      base,
    });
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
    if (!trace || tab !== "Events") return;
    const id = trace.id;
    let stop = false;
    let timer: ReturnType<typeof setTimeout>;
    let cursor = trace.events.at(-1)?.sequence ?? 0;
    async function replay() {
      try {
        const events = await api<Trace["events"]>({
          action: "run-events",
          id,
          base: cursor,
        });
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
  async function send() {
    setPending(true);
    setError("");
    setTrace(undefined);
    setAnswer("");
    try {
      const result = await api<{
        id: string;
        content: unknown;
        status: string;
      }>({
        action: "playground",
        config: { agent, thread, event: crypto.randomUUID(), text: question },
      });
      setQuestion("");
      setAnswer(
        typeof result.content === "string"
          ? result.content
          : JSON.stringify(result.content ?? result.status),
      );
      if (rights.traces) {
        if (initialRun === result.id) await inspect(result.id);
        else visit(result.id);
      }
    } catch (e) {
      fail(e);
    } finally {
      setPending(false);
    }
  }
  return (
    <div className="workbench">
      <div className="section-title">
        <h1>Runs &amp; traces</h1>
        <Button variant="secondary" onClick={() => refresh().catch(fail)}>
          Refresh runs
        </Button>
      </div>
      {error && <p role="alert">{error}</p>}
      {rights.execute && agents.length > 0 && (
        <section className="panel editor mb-5">
          <header>
            <h2>Playground</h2>
            <Button
              variant="ghost"
              disabled={pending}
              onClick={() => {
                setThread(crypto.randomUUID());
                setAnswer("");
                visit();
              }}
            >
              <RotateCcw size={14} />
              New conversation
            </Button>
          </header>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void send();
            }}
            className="turn"
          >
            <Select
              aria-label="Agent"
              value={agent}
              disabled={pending}
              onChange={(e) => {
                setAgent(e.target.value);
                setThread(crypto.randomUUID());
                setAnswer("");
              }}
            >
              {agents.map((a) => (
                <NativeSelectOption key={a.key}>{a.id}</NativeSelectOption>
              ))}
            </Select>
            <TextField
              aria-label="Message"
              placeholder="Send a message to this agent"
              value={question}
              disabled={pending}
              onChange={(e) => setQuestion(e.target.value)}
            />
            <Button
              type="submit"
              loading={pending}
              disabled={!question.trim() || !agent}
            >
              Run <ArrowRight size={15} />
            </Button>
          </form>
          <small>
            Runs the active Web configuration. Live providers and tools can
            incur costs or external effects.
          </small>
          {answer && <pre>{answer}</pre>}
        </section>
      )}
      {rights.traces && (
        <div className="columns">
          <div className="panel list">
            <TextField
              aria-label="Filter runs"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Filter loaded runs"
            />
            {runs
              .filter((r) =>
                [r.id, r.trace_id, r.workflow, r.agent, r.status]
                  .join(" ")
                  .toLowerCase()
                  .includes(filter.toLowerCase()),
              )
              .map((r) => (
                <RegistryButton
                  variant="ghost"
                  key={r.id}
                  className="item"
                  aria-pressed={trace?.id === r.id}
                  onClick={() => visit(r.id)}
                >
                  <span>
                    {r.workflow}
                    <small>
                      {r.id.slice(0, 9)} · {r.status}
                    </small>
                  </span>
                </RegistryButton>
              ))}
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
                  <span className="environment">{trace.status}</span>
                </header>
                <small>
                  Run {trace.id}
                  <br />
                  Trace {trace.trace_id ?? "unavailable"}
                  <br />
                  {trace.release} · Generation{" "}
                  {trace.generation ?? "unversioned"}
                </small>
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
                  <Waterfall spans={trace.spans} />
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
                    <h3>Metrics for retained spans</h3>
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
                      .sort((a, b) => a.time_ms - b.time_ms)
                      .map((l) => (
                        <pre id={"span-" + l.span_id} key={l.span_id}>
                          {new Date(l.time_ms).toISOString()} · {l.event} ·{" "}
                          {l.operation} · {l.outcome}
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
