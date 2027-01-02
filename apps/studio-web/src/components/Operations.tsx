import { useEffect, useState } from "react";
import { Button } from "@accord360/ui";
import { ArrowUpRight, RefreshCw } from "lucide-react";
import { Link } from "@tanstack/react-router";
import { overview, type Overview, type Run, type RunStats } from "../api/runs";
import { MetricsTable } from "./HarnessActivity";
import { duration, formatTime, Status } from "./runs/Runs";
import "./Operations.css";

const ranges = [
  [1, "1h"],
  [6, "6h"],
  [24, "24h"],
  [168, "7d"],
  [720, "30d"],
] as const;
const timestamp = (ms: number) =>
  new Date(ms).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
export function successRate(s: RunStats) {
  const terminal = s.succeeded + s.failed + s.cancelled;
  return terminal ? +((s.succeeded / terminal) * 100).toFixed(1) + "%" : "—";
}
function Trend({
  data,
  latency = false,
}: {
  data: Overview;
  latency?: boolean;
}) {
  const [focus, setFocus] = useState<number>();
  const { buckets, start, end } = data;
  const peak = Math.max(
    1,
    ...buckets.map((b) => (latency ? (b.p95 ?? 0) : b.count)),
  );
  const at = (i: number) => start + ((end - start) * i) / buckets.length;
  const describe = (b: RunStats) =>
    latency
      ? b.timed
        ? "p50 " +
          duration(b.p50) +
          " · p95 " +
          duration(b.p95) +
          " · " +
          b.timed +
          " timed"
        : "No timed runs"
      : b.count + " starts · " + b.failed + " failed";
  return (
    <figure className="op-chart">
      <figcaption>
        <strong>{latency ? "Run latency" : "Run volume"}</strong>
        <small>{latency ? "p50 / p95" : "Starts / failed"}</small>
      </figcaption>
      <div className="op-bars">
        {buckets.map((b, i) => (
          <button
            type="button"
            key={i}
            aria-label={timestamp(at(i)) + " · " + describe(b)}
            onFocus={() => setFocus(i)}
            onBlur={() => setFocus(undefined)}
            onMouseEnter={() => setFocus(i)}
            onMouseLeave={() => setFocus(undefined)}
            onClick={() => setFocus(i)}
          >
            {latency
              ? b.timed > 0 && (
                  <>
                    <i
                      className="op-upper"
                      style={{ height: ((b.p95 ?? 0) / peak) * 100 + "%" }}
                    />
                    <i
                      className="op-lower"
                      style={{ height: ((b.p50 ?? 0) / peak) * 100 + "%" }}
                    />
                  </>
                )
              : b.count > 0 && (
                  <>
                    <i style={{ height: (b.count / peak) * 100 + "%" }} />
                    {b.failed > 0 && (
                      <i
                        className="op-failed"
                        style={{ height: (b.failed / peak) * 100 + "%" }}
                      />
                    )}
                  </>
                )}
          </button>
        ))}
      </div>
      <div className="op-axis">
        <span>{formatTime(start)}</span>
        <span>{formatTime(end)}</span>
      </div>
      <small aria-live="polite">
        {focus == null
          ? (latency
              ? "Peak p95 · " +
                (data.stats.timed
                  ? duration(Math.max(...buckets.map((b) => b.p95 ?? 0)))
                  : "—")
              : "Peak volume · " +
                Math.max(...buckets.map((b) => b.count)) +
                " runs") + " · Select a bar for details"
          : formatTime(at(focus)) +
            " – " +
            formatTime(at(focus + 1)) +
            " · " +
            describe(buckets[focus])}
      </small>
    </figure>
  );
}
function RunLinks({ runs }: { runs: Run[] }) {
  return (
    <div>
      {runs.map((r) => (
        <Link
          className="op-link"
          key={r.id}
          to="/runs/$runId"
          params={{ runId: r.id }}
          search={{ view: "traces", span: r.diagnostic?.span }}
        >
          <span>
            <strong>{r.workflow}</strong>
            <small>
              {[
                r.failed_step,
                r.diagnostic?.operation?.replace(/^agent360\./, ""),
                (r.diagnostic?.reason ?? r.reason)?.replaceAll("_", " "),
              ]
                .filter(Boolean)
                .join(" · ") || r.id.slice(0, 12)}
            </small>
          </span>
          <span>
            {duration(r.duration_ms)}
            <small>{formatTime(r.created_ms)}</small>
          </span>
          <Status run={r} />
          <ArrowUpRight aria-hidden="true" />
        </Link>
      ))}
    </div>
  );
}
export function Health({ data }: { data: Overview }) {
  const { stats: s, metrics } = data;
  const terminal = s.failed + s.succeeded + s.cancelled;
  const signal = !s.count
    ? "No runs in range"
    : s.failed
      ? s.failed + " failed"
      : s.cancelled
        ? s.cancelled + " cancelled"
        : !terminal
          ? "No terminal outcomes"
          : "No failed runs";
  return (
    <>
      <div className="op-period">
        <span>
          {timestamp(data.start)} – {timestamp(data.end)} · Local time
        </span>
        <strong data-issue={s.failed > 0}>{signal}</strong>
      </div>
      <div className="op-stats">
        {[
          [
            "Runs",
            s.count.toLocaleString(),
            s.count - terminal + " nonterminal",
          ],
          [
            "Success rate",
            successRate(s),
            s.succeeded + " of " + terminal + " terminal",
          ],
          ["Failed", s.failed, s.cancelled + " cancelled"],
          ["p50 latency", duration(s.p50), s.timed + " timed runs"],
          ["p95 latency", duration(s.p95), "p99 · " + duration(s.p99)],
        ].map(([title, value, hint]) => (
          <div key={title}>
            <small>{title}</small>
            <strong data-issue={title === "Failed" && s.failed > 0}>
              {value}
            </strong>
            <small>{hint}</small>
          </div>
        ))}
      </div>
      {s.count > 0 ? (
        <>
          <div className="op-pair">
            <Trend data={data} />
            <Trend data={data} latency />
          </div>
          <div className="op-pair">
            <section>
              <h2>Recent failures</h2>
              {data.failures.length ? (
                <RunLinks runs={data.failures} />
              ) : (
                <p>No failed runs in this window.</p>
              )}
            </section>
            <section>
              <h2>Recent runs</h2>
              <RunLinks runs={data.recent} />
            </section>
          </div>
        </>
      ) : (
        <p className="op-quiet">
          No run starts recorded in this window. Choose Latest activity to
          inspect an earlier window or open all runs.
        </p>
      )}
      {data.untimed > 0 && (
        <p>{data.untimed} runs without start times excluded across history.</p>
      )}
      {data.diagnostics_partial && (
        <p role="status">Some stored diagnostics are unavailable.</p>
      )}
      <details className="op-service">
        <summary>
          Harness operations{" "}
          <small>
            Service-wide · includes nested calls ·{" "}
            {metrics.status !== "ok"
              ? metrics.status
              : metrics.rows.length
                ? Math.round(
                    metrics.rows.reduce((n, r) => n + r.count, 0),
                  ).toLocaleString() +
                  " operations · " +
                  Math.round(
                    metrics.rows
                      .filter((r) => r.outcome === "failure")
                      .reduce((n, r) => n + r.count, 0),
                  ).toLocaleString() +
                  " failures"
                : "No activity observed"}
          </small>
        </summary>
        <MetricsTable data={metrics} shared />
      </details>
    </>
  );
}
export function Operations({ inspect }: { inspect: (id?: string) => void }) {
  const [hours, setHours] = useState(24);
  const [latest, anchor] = useState(false);
  const [revision, refresh] = useState(0);
  const [data, set] = useState<Overview>();
  const [error, fail] = useState(false);
  useEffect(() => {
    let live = true;
    set(undefined);
    fail(false);
    overview(hours, latest)
      .then((d) => {
        if (live) {
          if (d.stats) set(d);
          else fail(true);
        }
      })
      .catch(() => {
        if (live) fail(true);
      });
    return () => {
      live = false;
    };
  }, [hours, latest, revision]);
  return (
    <section className="ops" aria-label="Operational health">
      <header>
        <h2>Run health</h2>
        <div role="group" aria-label="Time range">
          {ranges.map(([n, label]) => (
            <button
              key={n}
              aria-pressed={hours === n}
              onClick={() => setHours(n)}
            >
              {label}
            </button>
          ))}
        </div>
        <Button
          variant={latest ? "secondary" : "ghost"}
          aria-pressed={latest}
          onClick={() => anchor(!latest)}
        >
          {latest ? "Return to now" : "Latest activity"}
        </Button>
        <Button
          variant="ghost"
          aria-label="Refresh dashboard"
          onClick={() => refresh((n) => n + 1)}
        >
          <RefreshCw />
        </Button>
        <Button variant="secondary" onClick={() => inspect()}>
          All runs <ArrowUpRight />
        </Button>
      </header>
      {latest && (
        <small>Window ends at the latest timestamped run when available.</small>
      )}
      {error ? (
        <p role="alert">Run overview unavailable. Refresh or open all runs.</p>
      ) : data ? (
        <Health data={data} />
      ) : (
        <p role="status">Loading run health…</p>
      )}
    </section>
  );
}
