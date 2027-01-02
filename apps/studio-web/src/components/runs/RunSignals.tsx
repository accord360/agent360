import { useMemo, useState } from "react";
import { ChevronRight } from "lucide-react";
import { Button, NativeSelect, TextField } from "@accord360/ui";
import terms from "../../telemetry.json";
import type { Trace, Activity } from "../../api/runs";
import { MetricsTable } from "../HarnessActivity";

type Signal = {
  activity?: Activity;
  kind: "Span" | "Log";
  id: string;
  ms?: number;
  nanos: number;
  operation: string;
  outcome: string;
  reason?: string;
  duration?: number;
  parent?: string | null;
  event?: string;
  message?: string;
  severity?: string;
  trigger?: string;
};
function stamp(ms?: number, nanos = 0) {
  if (ms == null || !Number.isFinite(new Date(ms).valueOf()))
    return { ms: undefined, nanos: 0 };
  return { ms, nanos };
}
export function logTime(log: NonNullable<Trace["logs"]>[number]) {
  if (log.time) {
    const ms = Date.parse(log.time);
    if (Number.isFinite(ms)) {
      const fraction = /\.(\d+)/.exec(log.time)?.[1] ?? "";
      return stamp(ms, Number(fraction.slice(3, 9).padEnd(6, "0")));
    }
  }
  return stamp(log.time_ms);
}
export function spanTime(s: Trace["spans"][number]) {
  return s.started_us == null ? stamp(s.started_ms) : microTime(s.started_us);
}
export function chronological(
  a: ReturnType<typeof stamp>,
  b: ReturnType<typeof stamp>,
) {
  return (a.ms ?? Infinity) - (b.ms ?? Infinity) || a.nanos - b.nanos;
}
export function timeline(trace: Trace): Signal[] {
  const signals: Signal[] = trace.spans.map((s) => ({
    kind: "Span",
    activity: s.activity,
    id: s.context.span_id,
    ...spanTime(s),
    parent: s.parent_span_id,
    operation: s.operation,
    outcome: s.outcome,
    reason: s.reason,
    duration: s.duration_seconds * 1000,
  }));
  for (const log of trace.logs ?? [])
    signals.push({
      kind: "Log",
      activity: log.activity,
      id: log.span_id,
      ...logTime(log),
      event: log.event,
      message: log.message,
      severity: log.severity,
      trigger: log.trigger,
      duration:
        log.duration_seconds == null ? undefined : log.duration_seconds * 1000,
      operation: log.operation,
      outcome: log.outcome,
      reason: log.reason,
    });
  return signals.sort(
    (a, b) =>
      chronological(a, b) ||
      (a.kind !== b.kind
        ? a.kind === "Span"
          ? -1
          : 1
        : a.id.localeCompare(b.id)),
  );
}
type Instant = ReturnType<typeof stamp>;
export function relative(time: Instant, origin?: Instant) {
  return time.ms == null || origin?.ms == null
    ? undefined
    : time.ms - origin.ms + (time.nanos - origin.nanos) / 1e6;
}
export function utc(time: Instant) {
  return time.ms == null
    ? "Unknown time"
    : new Date(time.ms)
        .toISOString()
        .replace("Z", String(time.nanos).padStart(6, "0") + "Z");
}
export function offsetLabel(value?: number) {
  if (value == null) return "—";
  if (value === 0) return "+0 ms";
  return (
    "+" +
    (value < 0.001
      ? Math.round(value * 1e6) + " ns"
      : value < 1
        ? +(value * 1000).toFixed(2) + " µs"
        : +value.toFixed(3) + " ms")
  );
}
export function signalOrigin(trace: Trace, signals = timeline(trace)) {
  let first: Instant | undefined = signals.find((s) => s.ms != null);
  for (const span of trace.spans)
    for (const event of span.events ?? []) {
      if (event.time_us == null) continue;
      const instant = microTime(event.time_us);
      if (instant.ms != null && (!first || chronological(instant, first) < 0))
        first = instant;
    }
  return first;
}
export function microTime(us: number) {
  return stamp(Math.floor(us / 1000), (us % 1000) * 1000);
}
const name = (s: string) => s.replace(/^agent360\./, "").replaceAll("_", " ");
const elapsed = (ms: number) =>
  ms < 1
    ? "<1 ms"
    : ms < 1000
      ? Math.round(ms) + " ms"
      : (ms / 1000).toFixed(2) + " s";
function localTime(ms: number) {
  const t = new Date(ms);
  return (
    [t.getHours(), t.getMinutes(), t.getSeconds()]
      .map((n) => String(n).padStart(2, "0"))
      .join(":") +
    "." +
    String(t.getMilliseconds()).padStart(3, "0")
  );
}

export function RunSignals({
  trace,
  logsOnly = false,
  initialSpan,
  onSpan,
}: {
  trace: Trace;
  logsOnly?: boolean;
  initialSpan?: string;
  onSpan?: (span: string) => void;
}) {
  const [query, setQuery] = useState("");
  const [issues, setIssues] = useState(false);
  const [span, focus] = useState(initialSpan ?? "");
  const [severity, filterSeverity] = useState("");
  const signals = useMemo(() => timeline(trace), [trace.spans, trace.logs]);
  const [showRoutine, setRoutine] = useState(false);
  const routine = (s: Signal) =>
    s.event === terms.event.COMPLETED &&
    s.outcome === "success" &&
    !s.reason &&
    !s.message;
  const legacyCount = signals.filter(routine).length;
  const needle = query.trim().toLowerCase();
  const visible = signals.filter(
    (s) =>
      (showRoutine || needle || span || severity || !routine(s)) &&
      (!severity || (s.severity ?? "unknown") === severity) &&
      (!logsOnly || s.kind === "Log") &&
      (!issues ||
        s.severity === "ERROR" ||
        s.severity === "WARN" ||
        s.reason ||
        [
          "failed",
          "failure",
          "error",
          "rejected",
          "fallback",
          "cancelled",
          "timeout",
        ].includes(s.outcome)) &&
      (!span || span === s.id) &&
      [
        s.id,
        s.operation,
        s.reason,
        s.outcome,
        s.event,
        s.kind,
        s.message,
        s.severity,
        s.trigger,
        s.activity?.target,
        s.activity?.tool,
      ]
        .join(" ")
        .toLowerCase()
        .includes(needle),
  );
  const start = signalOrigin(trace, signals);
  return (
    <section aria-label={logsOnly ? "Run logs" : "Run timeline"}>
      <div className="signal-tools">
        <TextField
          aria-label="Search signals"
          type="search"
          placeholder="Search operation, span ID or reason"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <Button
          variant={issues ? "secondary" : "ghost"}
          aria-pressed={issues}
          onClick={() => setIssues(!issues)}
        >
          Issues only
        </Button>
        {logsOnly && (
          <NativeSelect
            className="signal-level"
            aria-label="Log severity"
            value={severity}
            onChange={(e) => filterSeverity(e.target.value)}
          >
            <option value="">All severities</option>
            <option value="ERROR">Error</option>
            <option value="WARN">Warning</option>
            <option value="INFO">Info</option>
            <option value="unknown">Unknown / legacy</option>
          </NativeSelect>
        )}
        {span && (
          <Button variant="secondary" onClick={() => focus("")}>
            Clear span filter · {span}
          </Button>
        )}
        {legacyCount > 0 && !needle && !span && !severity && !issues && (
          <Button
            variant="secondary"
            aria-pressed={showRoutine}
            onClick={() => setRoutine(!showRoutine)}
          >
            {showRoutine ? "Hide" : "Show"} {legacyCount} legacy success{" "}
            {legacyCount === 1 ? "log" : "logs"}
          </Button>
        )}
        <small role="status">
          {visible.length} {logsOnly ? "logs" : "signals"} · Local time · +
          elapsed since first signal
        </small>
      </div>
      {!visible.length && (
        <p className="runs-empty">
          {needle || issues || span || severity
            ? "No matching signals."
            : logsOnly
              ? legacyCount
                ? "Only legacy success logs were recorded. Show them above or search to include them."
                : "No logs retained for this trace."
              : "No timed signals retained. Open Events for recorded workflow history."}
        </p>
      )}
      {visible.map((s, i) => {
        const offset = relative(s, start);
        return (
          <details
            className="signal-row"
            key={[s.kind, s.id, s.ms, s.nanos, i].join("-")}
          >
            <summary>
              <ChevronRight
                className="signal-chevron"
                size={17}
                aria-hidden="true"
              />
              <span
                title={
                  s.ms == null ? undefined : new Date(s.ms).toLocaleString()
                }
              >
                {s.ms == null ? "Unknown time" : localTime(s.ms)}
                <small>{offsetLabel(offset)}</small>
              </span>
              <span className="signal-type" data-kind={s.severity ?? s.kind}>
                {s.severity ?? s.kind}
              </span>
              <span>
                <strong>{s.message ?? name(s.operation)}</strong>
                {s.activity && (
                  <small>
                    {[
                      s.activity.target ?? s.activity.tool,
                      s.activity.turn && "Turn " + s.activity.turn,
                      s.activity.attempt && "Attempt " + s.activity.attempt,
                      s.activity.call && "Call " + s.activity.call,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                )}
                {s.message && <small>{name(s.operation)}</small>}
                {s.event === terms.event.COMPLETED && (
                  <small>Legacy operation record</small>
                )}
                {s.reason && <small>{name(s.reason)}</small>}
              </span>
              <span data-outcome={s.outcome}>{name(s.outcome)}</span>
              <span>{s.duration == null ? "" : elapsed(s.duration)}</span>
            </summary>
            <div className="signal-more">
              {Object.entries(s.activity ?? {})
                .filter(([, v]) => v != null)
                .map(([k, v]) => (
                  <code key={k}>
                    {k} = {v}
                  </code>
                ))}
              <code>operation = {s.operation}</code>
              <span>Outcome · {s.outcome}</span>
              {s.reason && <code>reason = {s.reason}</code>}
              {s.kind === "Log" && (
                <span>Severity · {s.severity ?? "Unknown"}</span>
              )}
              {onSpan &&
                s.kind === "Log" &&
                (trace.spans.some(
                  (candidate) => candidate.context.span_id === s.id,
                ) ? (
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => onSpan(s.id)}
                  >
                    Inspect span
                  </Button>
                ) : (
                  <small>Span unavailable</small>
                ))}
              {s.trigger && <span>Trigger · {name(s.trigger)}</span>}
              {s.duration != null && (
                <span>Duration · {Number(s.duration.toPrecision(12))} ms</span>
              )}
              {trace.trace_id && <span>Trace · {trace.trace_id}</span>}
              {s.event && <span>Event · {s.event}</span>}
              {s.ms != null && <time>{utc(s)}</time>}
              <span>Span · {s.id}</span>
              {s.parent && <span>Parent · {s.parent}</span>}
              {!logsOnly && !span && (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => focus(s.id)}
                >
                  Isolate span and logs
                </Button>
              )}
            </div>
          </details>
        );
      })}
    </section>
  );
}
export function RunMetrics({ trace }: { trace: Trace }) {
  return (
    <section className="run-measurements">
      <h3>Measured in this trace</h3>
      <div className="run-measures">
        {["model", "tool"].map((kind) => {
          const rows =
            trace.metrics?.filter((m) => m.operation === "agent360." + kind) ??
            [];
          const calls = rows.reduce((n, r) => n + r.count, 0);
          return (
            <div key={kind}>
              <strong>
                {kind === "model" ? "Model requests" : "Tool calls"}
              </strong>
              <p>
                {calls
                  ? calls +
                    " measured · " +
                    elapsed(
                      rows.reduce((n, r) => n + r.duration_seconds * 1000, 0),
                    ) +
                    " combined · " +
                    rows
                      .filter((r) => r.outcome === "failure")
                      .reduce((n, r) => n + r.count, 0) +
                    " failed"
                  : "No measurements retained"}
              </p>
            </div>
          );
        })}
      </div>
      <h3>Operation details</h3>
      <small>
        Totals include nested operations and can exceed elapsed run time.
      </small>
      {!trace.metrics?.length ? (
        <p>No retained operation measurements.</p>
      ) : (
        <div className="metric-scroll">
          <table>
            <thead>
              <tr>
                <th>Operation</th>
                <th>Outcome</th>
                <th>Calls</th>
                <th>Total duration</th>
                <th>Mean duration</th>
              </tr>
            </thead>
            <tbody>
              {trace.metrics.map((m, i) => (
                <tr key={i}>
                  <th scope="row" title={m.exemplar?.span_id}>
                    {name(m.operation)}
                    {m.trigger && " · " + m.trigger}
                  </th>
                  <td data-outcome={m.outcome}>{m.outcome}</td>
                  <td>{m.count}</td>
                  <td>{elapsed(m.duration_seconds * 1000)}</td>
                  <td>
                    {m.count
                      ? elapsed((m.duration_seconds * 1000) / m.count)
                      : "—"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <h3>Service activity around this run</h3>
      <small>
        Includes all runs on this harness during the measurement window.
      </small>
      <MetricsTable
        historical
        data={trace.service_metrics ?? { status: "unavailable" }}
      />
    </section>
  );
}
