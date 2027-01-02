import { NativeSelect } from "@accord360/ui";
import { useState } from "react";
import type { Span, Trace } from "../../api/runs";
import { messageSpan, type Exchange } from "./Exchange";
import terms from "../../telemetry.json";
const a = terms.attribute;
type Field = { group: string; key: string; value: string; type: string };
const field = (group: string, key: string, value: unknown): Field => ({
  group,
  key,
  value: typeof value === "object" ? JSON.stringify(value) : String(value),
  type: typeof value,
});
function fields(group: string, values: Record<string, unknown>) {
  return Object.entries(values).flatMap(([key, v]) =>
    v == null ? [] : [field(group, key, v)],
  );
}
// Build the waterfall index from the safe trace projection only. Resolved
// conversation and tool data are intentionally absent from its signature.
export function publicFields(trace: Trace, s: Span) {
  const activity = s.activity ?? {},
    w = s.workspace;
  const tags: Record<string, unknown> = {
    [a.KEY_STEP]: s.key_step_source === "legacy" ? undefined : s.key_step,
    operation: s.operation,
    outcome: s.outcome,
    [a.RUN_ID]: s.run_id,
    [a.TRIGGER_KIND]: s.trigger,
    [a.EXECUTION_ID]: s.execution_id,
    [a.REASON]: s.reason,
    [a.TARGET]: activity.target,
    [a.TURN]: activity.turn,
    [a.ATTEMPT]: activity.attempt,
    [a.CALL]: activity.call,
    [a.TOOL_NAME]: activity.tool,
    [a.QUESTION_REF]: activity.question_ref,
    [a.REPLY_REF]: activity.reply_ref,
    "agent360.lease": w?.lease,
    "agent360.job": w?.operation,
    "agent360.consumer": w?.consumer,
    "agent360.adapter": w?.adapter,
    "agent360.bytes": w?.bytes,
    "agent360.cleanup": w?.cleanup,
    ...s.attributes,
  };
  const context = fields("Context", {
    trace_id: s.context.trace_id ?? trace.trace_id,
    span_id: s.context.span_id,
    parent_span_id: s.parent_span_id,
    sampled: s.context.sampled,
    "link.trace_id": s.link?.trace_id,
    "link.span_id": s.link?.span_id,
    count: s.count,
  });
  const span = fields("Span", tags).map((f) =>
    f.key.startsWith("otel.scope.") ? { ...f, group: "Scope" } : f,
  );
  const events = (s.events ?? []).flatMap((e, i) =>
    fields("Event " + (i + 1), {
      event: e.name,
      "agent360.reason": e.reason,
      timestamp_us: e.time_us,
    }),
  );
  return [
    ...span,
    ...fields("Resource", s.resource ?? {}),
    ...context,
    ...(s.key_step_source === "legacy"
      ? fields("Legacy estimate", { [a.KEY_STEP]: s.key_step })
      : []),
    ...events,
  ];
}
export function matchesField(f: Field, query: string) {
  return [f.key, f.value, f.group, f.type, f.key + "=" + f.value].some((v) =>
    v.toLowerCase().includes(query.trim().toLowerCase()),
  );
}
export function localFields(
  trace: Trace,
  span: Span,
  exchange?: Exchange | null,
) {
  const rows: Field[] = [];
  const gap: string[] = [];
  const id = span.context.span_id;
  const role =
    span.operation === "agent360.dispatch" && span.trigger === "user_message"
      ? "question"
      : span.operation === "agent360.reply"
        ? "answer"
        : null;
  if (role) {
    const message = exchange?.[role];
    if (
      message &&
      messageSpan(trace, role, message.ref)?.context.span_id === id
    )
      rows.push(
        field(
          "Resolved message",
          role === "question" ? "Question" : "Final reply",
          message.text,
        ),
      );
    else
      gap.push(
        exchange === undefined
          ? "Checking message access…"
          : "No uniquely matched message available in this scope.",
      );
  }
  const details = exchange?.details?.[id];
  if (span.operation === "agent360.tool") {
    for (const direction of ["input", "output"] as const) {
      const value =
        details?.tool && details.tool === span.activity?.tool
          ? details[direction]
          : undefined;
      if (value == null)
        gap.push("Tool " + direction + " not recorded or withheld.");
      else if (!Object.keys(value).length)
        rows.push(field("Tool " + direction, direction, value));
      else rows.push(...fields("Tool " + direction, value));
    }
  }
  if (span.operation === "agent360.step") {
    for (const direction of ["input", "output"] as const) {
      const key =
        direction === "input"
          ? details?.input_message
          : details?.output_message;
      const message = key && exchange?.[key];
      if (message)
        rows.push(field("Step", direction + " · " + key, message.text));
      else gap.push("Step " + direction + " not recorded or withheld.");
    }
  }
  if (span.operation === "agent360.model") {
    const turns = (trace.flow?.visits ?? [])
      .flatMap((v) => v.attempts.flatMap((t) => t.loops ?? []))
      .flatMap((l) => l.iterations)
      .filter((t) => t.span_ids?.includes(id));
    if (turns.length === 1) {
      const t = turns[0];
      rows.push(
        ...fields("Model turn", {
          attempts: t.attempts,
          model_ms: t.model_ms,
          responded: t.responded,
          requested_tools: t.requested,
          cached: t.cached,
          replayed: t.replayed,
        }),
      );
    }
    gap.push(
      "Raw model prompts and completions are not available. See the run exchange for user-visible text.",
    );
  }
  return { rows, gap };
}
export function SpanAttributes({
  span,
  trace,
  exchange,
}: {
  span: Span;
  trace: Trace;
  exchange?: Exchange | null;
}) {
  const [query, setQuery] = useState(""),
    [scope, choose] = useState("");
  const { rows, gap } = localFields(trace, span, exchange);
  const all = [...rows, ...publicFields(trace, span)];
  const groups = Array.from(new Set(all.map((f) => f.group)));
  const matches = all.filter(
    (f) => (!scope || scope === f.group) && matchesField(f, query),
  );
  const hidden = Object.values(span.withheld ?? {}).reduce(
    (n, v) => n + (v ?? 0),
    0,
  );
  const clear = () => {
    setQuery("");
    choose("");
  };
  return (
    <section className="span-attributes" aria-label="Selected span attributes">
      <h4>
        Attributes{" "}
        <span role="status">
          {matches.length} of {all.length}
        </span>
      </h4>
      <div className="attribute-controls">
        <input
          type="search"
          autoComplete="off"
          spellCheck={false}
          aria-label="Search attributes"
          placeholder="Search keys and values"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              clear();
            }
          }}
        />
        <NativeSelect
          aria-label="Filter attributes by group"
          value={scope}
          onChange={(e) => choose(e.target.value)}
        >
          <option value="">All groups</option>
          {groups.map((g) => (
            <option key={g} value={g}>
              {g} ({all.filter((f) => f.group === g).length})
            </option>
          ))}
        </NativeSelect>
        <button type="button" onClick={clear} disabled={!scope && !query}>
          Clear
        </button>
      </div>
      {hidden > 0 && (
        <small>{hidden} attributes withheld by the telemetry policy.</small>
      )}
      {!matches.length && <p>No matching attributes.</p>}
      {groups.map((group) => {
        const list = matches.filter((f) => f.group === group);
        return (
          list.length > 0 && (
            <div className="attribute-group" key={group}>
              <h5>
                {group} · {list.length}
              </h5>
              <dl>
                {list.map((f) => (
                  <div key={f.key}>
                    <dt>
                      {f.key}
                      <small>{f.type}</small>
                    </dt>
                    <dd>{f.value === "" ? '""' : f.value}</dd>
                  </div>
                ))}
              </dl>
            </div>
          )
        );
      })}
      {!scope && !query && gap.map((text) => <small key={text}>{text}</small>)}
    </section>
  );
}
