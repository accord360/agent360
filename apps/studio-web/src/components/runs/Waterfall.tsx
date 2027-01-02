import { SpanAttributes, publicFields, matchesField } from "./SpanAttributes";
import { actionName, type Exchange } from "./Exchange";
import { useMemo, useState, useEffect, useRef } from "react";
import { ChevronRight } from "lucide-react";
import type { Span, Trace } from "../../api/runs";
import {
  chronological,
  logTime,
  microTime,
  offsetLabel,
  relative,
  signalOrigin,
  spanTime,
  utc,
} from "./RunSignals";

type Node = {
  hiddenParent?: boolean;
  span: Span;
  depth: number;
  branch: boolean;
  detached: boolean;
};
const id = (s: Span) => s.context.span_id;
const label = (s: string) => s.replace(/^agent360\./, "").replaceAll("_", " ");
const lengthMs = (s: Span) =>
  s.duration_seconds == null ? undefined : s.duration_seconds * 1000;
const duration = (n?: number) =>
  n == null
    ? "—"
    : n === 0
      ? "0 ms"
      : n < 0.001
        ? Math.round(n * 1e6) + " ns"
        : n < 1
          ? +(n * 1000).toFixed(2) + " µs"
          : +n.toFixed(3) + " ms";

// Detached subtrees are retained. The second pass also covers cyclic inputs.
export function spanForest(spans: Span[]) {
  const ordered = [...spans].sort(
    (a, b) =>
      chronological(spanTime(a), spanTime(b)) || id(a).localeCompare(id(b)),
  );
  const ids = new Set(ordered.map(id));
  const children = new Map<string, Span[]>();
  const roots: Span[] = [];
  for (const s of ordered) {
    const parent = s.parent_span_id;
    if (!parent || !ids.has(parent)) roots.push(s);
    else {
      const group = children.get(parent) ?? [];
      group.push(s);
      children.set(parent, group);
    }
  }
  const rows: Node[] = [];
  const seen = new Set<string>();
  for (const root of [...roots, ...ordered]) {
    if (seen.has(id(root))) continue;
    const stack = [{ span: root, depth: 0 }];
    while (stack.length) {
      const { span, depth } = stack.pop()!;
      if (seen.has(id(span))) continue;
      seen.add(id(span));
      const nested = (children.get(id(span)) ?? []).filter(
        (c) => !seen.has(id(c)),
      );
      rows.push({
        span,
        depth,
        branch: nested.length > 0,
        detached: depth === 0 && !!span.parent_span_id,
      });
      for (let i = nested.length - 1; i >= 0; i--)
        stack.push({ span: nested[i], depth: depth + 1 });
    }
  }
  return rows;
}

// Keep original depths and parent IDs. A hidden direct parent is not
// replaced by another ancestor, including when the source forest is partial.
export function keyStepRows(rows: Node[]) {
  const selected = rows.filter(({ span }) => span.key_step === true);
  const ids = new Set(selected.map((r) => id(r.span)));
  return selected.map((r, i) => ({
    ...r,
    branch: r.branch && !!selected[i + 1] && selected[i + 1].depth > r.depth,
    hiddenParent:
      !r.detached && !!r.span.parent_span_id && !ids.has(r.span.parent_span_id),
  }));
}

function Attempts({ trace }: { trace: Trace }) {
  const rows = [...(trace.attempts ?? [])].sort((a, b) => a.start - b.start);
  if (!rows.length)
    return (
      <p>
        No retained spans or timed attempts. Open Events for the recorded
        workflow history.
      </p>
    );
  const start = rows[0].start;
  const width = Math.max(1, ...rows.map((a) => (a.end ?? a.start) - start));
  return (
    <section className="run-waterfall">
      <strong>Recorded step attempts</strong>
      <p>Spans unavailable. These timings come from saved workflow attempts.</p>
      {rows.map((a, i) => (
        <div
          key={i}
          className="span-row"
          title={new Date(a.start).toLocaleString()}
        >
          <span>
            {a.node} · attempt {a.number}
            <small>{a.outcome}</small>
          </span>
          <span className="track">
            {a.end != null && (
              <i
                data-state={a.outcome}
                style={{
                  left: ((a.start - start) / width) * 100 + "%",
                  width: ((a.end - a.start) / width) * 100 + "%",
                }}
              />
            )}
          </span>
          <small>{duration(a.end == null ? undefined : a.end - a.start)}</small>
        </div>
      ))}
    </section>
  );
}
type Origin = ReturnType<typeof signalOrigin>;
const spanName = (s: Span) =>
  [
    label(s.operation),
    s.activity?.target ?? s.activity?.tool ?? s.trigger,
    s.activity?.turn && "turn " + s.activity.turn,
    s.activity?.attempt && "attempt " + s.activity.attempt,
    s.activity?.call && "call " + s.activity.call,
  ]
    .filter(Boolean)
    .join(" · ");

// A latest-finish chain is a heuristic, not a reconstructed dependency graph.
export function criticalChain(rows: Node[], origin: Origin) {
  const path = new Set<string>();
  const children = new Map<string, Span[]>();
  const intervals: { start: number; end: number }[] = [];
  for (const { span, depth } of rows) {
    const parent = depth === 0 ? "" : span.parent_span_id!;
    const group = children.get(parent) ?? [];
    group.push(span);
    children.set(parent, group);
  }
  let key = "";
  while (children.has(key)) {
    let latest: { span: Span; start: number; end: number } | undefined;
    for (const span of children.get(key)!) {
      const start = relative(spanTime(span), origin),
        ms = lengthMs(span);
      if (
        start == null ||
        ms == null ||
        !Number.isFinite(ms) ||
        ms < 0 ||
        path.has(id(span))
      )
        continue;
      if (!latest || start + ms > latest.end)
        latest = { span, start, end: start + ms };
    }
    if (!latest) break;
    key = id(latest.span);
    path.add(key);
    intervals.push(latest);
  }
  let elapsed = 0,
    last = -Infinity;
  for (const { start, end } of intervals.sort((a, b) => a.start - b.start)) {
    elapsed += Math.max(0, end - Math.max(start, last));
    last = Math.max(last, end);
  }
  return { path, elapsed };
}

export function matchesSpan(trace: Trace, s: Span, query: string) {
  return (
    spanName(s).toLowerCase().includes(query.trim().toLowerCase()) ||
    publicFields(trace, s).some((f) => matchesField(f, query))
  );
}
function Inspector({
  exchange,
  trace,
  span,
  origin,
  onLogs,
}: {
  trace: Trace;
  span: Span;
  origin: Origin;
  exchange?: Exchange | null;
  onLogs?: (span: string) => void;
}) {
  const logs = (trace.logs ?? [])
    .filter((l) => l.span_id === id(span))
    .sort((a, b) => chronological(logTime(a), logTime(b)));
  const time = spanTime(span);
  const target = span.activity?.target;
  const title =
    span.operation === "agent360.step" && target
      ? actionName(trace.workflow, target)
      : span.operation === "agent360.reply"
        ? "Send reply"
        : spanName(span);
  return (
    <aside className="span-inspector" aria-label="Span inspector">
      <h3>{title}</h3>
      <small>{span.operation}</small>
      <dl>
        <dt>Status</dt>
        <dd data-outcome={span.outcome}>{span.outcome}</dd>
        <dt>Start (UTC)</dt>
        <dd>{utc(time)}</dd>
        <dt>Since first signal</dt>
        <dd>{offsetLabel(relative(time, origin))}</dd>
        <dt>Duration</dt>
        <dd>
          {span.duration_seconds == null
            ? "Unavailable"
            : span.duration_seconds + " s"}
        </dd>
      </dl>
      <h4>Errors and diagnostics</h4>
      <p>
        {span.reason
          ? label(span.reason)
          : ["failure", "failed", "rejected"].includes(span.outcome)
            ? "No additional error details retained."
            : "No diagnostics recorded."}
      </p>
      <SpanAttributes trace={trace} span={span} exchange={exchange} />
      <h4>Span events · {span.events?.length ?? 0}</h4>
      {!span.events?.length && <p>No span events retained.</p>}
      {span.events?.map((event, i) => (
        <p key={i}>
          {event.name} · {event.reason}
          <small>
            {event.time_us == null
              ? "Unknown time"
              : utc(microTime(event.time_us))}
          </small>
        </p>
      ))}
      <h4>Correlated logs · {logs.length}</h4>
      {!!logs.length && onLogs && (
        <button className="trace-link" onClick={() => onLogs(id(span))}>
          View matching logs ↗
        </button>
      )}
      {!logs.length && (
        <p>
          {trace.stores && trace.stores.logs == null
            ? "Log store unavailable."
            : "No matching logs retained."}
        </p>
      )}
      {logs.map((l, i) => (
        <p key={i}>
          <b>{l.severity ?? "Legacy operation record"}</b> ·{" "}
          {l.message ?? l.operation} · {l.outcome} {l.reason}
          <small>
            {offsetLabel(relative(logTime(l), origin))} · {utc(logTime(l))}
          </small>
        </p>
      ))}
    </aside>
  );
}

export function Waterfall({
  exchange,
  trace,
  initialSpan,
  onLogs,
}: {
  trace: Trace;
  exchange?: Exchange | null;
  initialSpan?: string;
  onLogs?: (span: string) => void;
}) {
  const [picked, select] = useState(initialSpan ?? "");
  const [zoom, setZoom] = useState(1),
    [width, resize] = useState(32);
  const [query, search] = useState(""),
    [highlight, toggle] = useState(false);
  const plot = useRef<HTMLDivElement>(null);
  const needle = query.toLowerCase().trim();
  const [collapsed, fold] = useState(new Set<string>());
  const [keyOnly, focusSteps] = useState(false);
  const full = useMemo(() => spanForest(trace.spans), [trace.spans]);
  const rows = useMemo(
    () => (keyOnly ? keyStepRows(full) : full),
    [keyOnly, full],
  );
  const origin = useMemo(() => signalOrigin(trace), [trace.spans, trace.logs]);
  const chain = useMemo(() => criticalChain(full, origin), [full, origin]);
  const matches = needle
    ? rows.filter(({ span }) => matchesSpan(trace, span, needle))
    : rows;
  const bound = (n: number) =>
    resize(Math.max(25, Math.min(55, Math.round(n))));
  const target =
    picked ||
    trace.diagnostic?.span ||
    rows.find(({ span }) => span.outcome === "failure")?.span.context.span_id;
  useEffect(() => {
    const el = plot.current?.querySelector<HTMLElement>('[data-active="true"]');
    if (el && plot.current && target) {
      plot.current.scrollTop = el.offsetTop - 60;
      const bar = el.querySelector("i");
      if (bar && zoom > 1)
        plot.current.scrollLeft = Math.max(
          0,
          bar.getBoundingClientRect().left -
            plot.current.getBoundingClientRect().left +
            plot.current.scrollLeft -
            plot.current.clientWidth * 0.45,
        );
    }
  }, [target, zoom, rows]);
  if (!full.length) return <Attempts trace={trace} />;
  if (!rows.length)
    return (
      <section className="run-waterfall">
        <strong>Trace spans · 0 of {full.length}</strong>
        <div className="trace-toolbar">
          <button aria-pressed="true" onClick={() => focusSteps(false)}>
            Key steps
          </button>
        </div>
        <p>No key steps in this trace.</p>
      </section>
    );
  let hiddenAt = Infinity;
  const visible = rows.filter((r) => {
    if (r.depth > hiddenAt) return false;
    hiddenAt = collapsed.has(id(r.span)) ? r.depth : Infinity;
    return true;
  });
  const active = (visible.find((r) => id(r.span) === target) ?? visible[0])
    .span;
  const end = full.reduce(
    (end, { span }) =>
      Math.max(
        end,
        (relative(spanTime(span), origin) ?? 0) + (lengthMs(span) ?? 0),
      ),
    0,
  );
  const index = matches.findIndex((r) => r.span === active);
  function jump(delta: number) {
    if (!matches.length) return;
    select(
      id(
        matches[
          index < 0 ? 0 : (index + delta + matches.length) % matches.length
        ].span,
      ),
    );
    fold(new Set());
  }
  const scale = Math.max(end, 0.000001);
  return (
    <section className="run-waterfall">
      <div className="timing-head">
        <strong>
          Trace spans · {visible.length} of {full.length}
        </strong>
        <small>Elapsed since first signal</small>
        {collapsed.size > 0 && (
          <button onClick={() => fold(new Set())}>Expand all</button>
        )}
      </div>
      <div className="trace-toolbar">
        <button
          type="button"
          aria-pressed={keyOnly}
          onClick={() => {
            fold(new Set());
            focusSteps(!keyOnly);
          }}
        >
          Key steps
        </button>
        <input
          aria-label="Search spans"
          placeholder="Span or attribute"
          type="search"
          value={query}
          onKeyDown={(e) => {
            if (e.key === "Enter") jump(e.shiftKey ? -1 : 1);
          }}
          onChange={(e) => {
            search(e.target.value);
            const term = e.target.value.toLowerCase().trim();
            if (term) {
              const hit = rows.find(({ span }) =>
                matchesSpan(trace, span, term),
              );
              if (hit) {
                fold(new Set());
                select(id(hit.span));
              }
            }
          }}
        />
        {needle && (
          <>
            <small role="status">
              {index + 1} / {matches.length}
            </small>
            <button onClick={() => jump(-1)} disabled={!matches.length}>
              Previous
            </button>
            <button onClick={() => jump(1)} disabled={!matches.length}>
              Next
            </button>
          </>
        )}
        <button
          disabled={zoom === 1}
          aria-label="Zoom out"
          onClick={() => setZoom(zoom / 2)}
        >
          −
        </button>
        <button onClick={() => setZoom(1)} title="Reset zoom">
          {zoom}×
        </button>
        <button
          disabled={zoom >= 16}
          aria-label="Zoom in"
          onClick={() => setZoom(zoom * 2)}
        >
          +
        </button>
        <button
          aria-pressed={highlight}
          onClick={() => {
            toggle(!highlight);
            fold(new Set());
          }}
        >
          Critical path ≈
        </button>
        <label>
          Inspector{" "}
          <input
            type="range"
            min="25"
            max="55"
            value={width}
            onChange={(e) => resize(Number(e.target.value))}
          />
        </label>
      </div>
      {keyOnly && full.some((r) => r.span.key_step_source === "legacy") && (
        <p className="path-note">
          Key steps estimated for legacy spans from recorded operations and
          outcomes. The timeline includes all elapsed time.
        </p>
      )}
      {target && !full.some((r) => id(r.span) === target) && (
        <p role="status">
          Requested span unavailable. Showing the first retained span.
        </p>
      )}
      {highlight && (
        <p className="path-note">
          {chain.path.size
            ? "Approximate critical path · " +
              duration(chain.elapsed) +
              " covered. Latest-finishing branch at each level, overlaps counted once. Dependencies may be incomplete."
            : "Insufficient timed spans to estimate a path."}
        </p>
      )}
      <div
        className="trace-split"
        style={
          { "--inspector": width + "%", "--zoom": zoom } as React.CSSProperties
        }
      >
        <div
          ref={plot}
          className="trace-plot"
          role="group"
          aria-label="Span waterfall"
        >
          <div className="trace-canvas" style={{ width: zoom * 100 + "%" }}>
            <div className="trace-axis">
              <span>Operation</span>
              <span>
                <b>0 ms</b>
                <b>{duration(end / 2)}</b>
                <b>{duration(end)}</b>
              </span>
              <span>Duration</span>
            </div>
            {visible.map(({ span, depth, branch, detached, hiddenParent }) => {
              const key = id(span),
                start = relative(spanTime(span), origin),
                ms = lengthMs(span);
              const closed = collapsed.has(key);
              return (
                <div
                  key={key}
                  className="trace-node"
                  data-active={active === span}
                  data-path={highlight && chain.path.has(key)}
                  data-hit={!!needle && matches.some((r) => r.span === span)}
                  style={
                    {
                      "--indent": Math.min(8, depth) * 12 + "px",
                    } as React.CSSProperties
                  }
                >
                  {branch && (
                    <button
                      className="branch-toggle"
                      aria-label={
                        (closed ? "Expand " : "Collapse ") + spanName(span)
                      }
                      aria-expanded={!closed}
                      onClick={() => {
                        const next = new Set(collapsed);
                        if (closed) next.delete(key);
                        else {
                          next.add(key);
                          select(key);
                        }
                        fold(next);
                      }}
                    >
                      <ChevronRight size={15} />
                    </button>
                  )}
                  <button
                    className="trace-pick"
                    aria-pressed={active === span}
                    onClick={() => select(key)}
                    title={
                      spanName(span) +
                      " · " +
                      utc(spanTime(span)) +
                      " · " +
                      offsetLabel(start) +
                      " · " +
                      span.outcome
                    }
                  >
                    <span>
                      {span.operation === "agent360.step" &&
                      span.activity?.target
                        ? actionName(trace.workflow, span.activity.target)
                        : spanName(span)}
                      <small data-outcome={span.outcome}>
                        {span.outcome}
                        {detached
                          ? " · detached"
                          : hiddenParent
                            ? " · parent hidden"
                            : ""}
                        {start == null ? " · unknown time" : ""}
                      </small>
                    </span>
                    <span className="trace-lane">
                      {start != null && ms != null && (
                        <i
                          data-state={span.outcome}
                          style={{
                            left: (start / scale) * 100 + "%",
                            width: (ms / scale) * 100 + "%",
                          }}
                        />
                      )}
                    </span>
                    <span>{duration(ms)}</span>
                  </button>
                </div>
              );
            })}
          </div>
        </div>
        <div
          className="trace-divider"
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize span inspector"
          aria-valuemin={25}
          aria-valuemax={55}
          aria-valuenow={width}
          aria-valuetext={width + "% inspector width"}
          tabIndex={0}
          title="Drag or use left and right arrows to resize the inspector"
          onPointerDown={(e) => {
            if (e.button === 0) {
              e.currentTarget.setPointerCapture(e.pointerId);
              e.currentTarget.focus();
            }
          }}
          onPointerMove={(e) => {
            if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
            const rect = e.currentTarget.parentElement!.getBoundingClientRect();
            bound(((rect.right - e.clientX) * 100) / rect.width);
          }}
          onKeyDown={(e) => {
            const next: Record<string, number> = {
              ArrowLeft: width + 2,
              ArrowRight: width - 2,
              Home: 25,
              End: 55,
            };
            if (Object.hasOwn(next, e.key)) {
              e.preventDefault();
              bound(next[e.key]);
            }
          }}
        />
        <Inspector
          exchange={exchange}
          onLogs={onLogs}
          key={id(active)}
          trace={trace}
          span={active}
          origin={origin}
        />
      </div>
    </section>
  );
}
