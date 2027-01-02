import { useMemo, useState } from "react";
import { Button, TextField } from "@accord360/ui";
import type { Trace } from "../../api/runs";
import { MetricsTable } from "../HarnessActivity";

type Signal = {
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
};
function stamp(ms?: number, nanos = 0) {
  if (ms == null || !Number.isFinite(new Date(ms).valueOf()))
    return { ms: undefined, nanos: 0 };
  return { ms, nanos };
}
function logTime(log: NonNullable<Trace["logs"]>[number]) {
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
  return s.started_us == null
    ? stamp(s.started_ms)
    : stamp(Math.floor(s.started_us / 1000), (s.started_us % 1000) * 1000);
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
      id: log.span_id,
      ...logTime(log),
      event: log.event,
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
}: {
  trace: Trace;
  logsOnly?: boolean;
}) {
  const [query, setQuery] = useState("");
  const [issues, setIssues] = useState(false);
  const [span, focus] = useState("");
  const signals = useMemo(() => timeline(trace), [trace.spans, trace.logs]);
  const needle = query.trim().toLowerCase();
  const visible = signals.filter(
    (s) =>
      (!logsOnly || s.kind === "Log") &&
      (!issues ||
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
      [s.id, s.operation, s.reason, s.outcome, s.event, s.kind]
        .join(" ")
        .toLowerCase()
        .includes(needle),
  );
  const start = trace.started_ms ?? trace.created_ms ?? signals[0]?.ms;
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
        {span && (
          <Button variant="secondary" onClick={() => focus("")}>
            Clear span filter
          </Button>
        )}
        <small role="status">
          {visible.length} {logsOnly ? "logs" : "signals"} · Local time
        </small>
      </div>
      {!visible.length && (
        <p className="runs-empty">
          {needle || issues || span
            ? "No matching signals."
            : logsOnly
              ? "No logs retained for this trace."
              : "No timed signals retained. Open Events for recorded workflow history."}
        </p>
      )}
      {visible.map((s, i) => {
        const offset =
          s.ms == null || start == null
            ? null
            : s.ms - start + s.nanos / 1000000;
        return (
          <details
            className="signal-row"
            key={[s.kind, s.id, s.ms, s.nanos, i].join("-")}
          >
            <summary>
              <span
                title={
                  s.ms == null ? undefined : new Date(s.ms).toLocaleString()
                }
              >
                {s.ms == null ? "Unknown time" : localTime(s.ms)}
                <small>
                  {offset == null
                    ? "—"
                    : (offset < 0 ? "−" : "+") +
                      Math.abs(offset).toFixed(1) +
                      " ms"}
                </small>
              </span>
              <span className="signal-type" data-kind={s.kind}>
                {s.kind}
              </span>
              <span>
                <strong>{name(s.operation)}</strong>
                {s.reason && <small>{name(s.reason)}</small>}
              </span>
              <span data-outcome={s.outcome}>{name(s.outcome)}</span>
              <span>{s.duration == null ? "" : elapsed(s.duration)}</span>
            </summary>
            <div className="signal-more">
              <code>{s.operation}</code>
              {s.event && <span>Event · {s.event}</span>}
              {s.ms != null && (
                <time>
                  {new Date(s.ms)
                    .toISOString()
                    .replace("Z", String(s.nanos).padStart(6, "0") + "Z")}
                </time>
              )}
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
      <h3>Selected trace</h3>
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
