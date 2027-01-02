import { useState, useEffect, type ReactNode } from "react";
import { api } from "../../api";
import type { Trace } from "../../api/runs";

type Message = { text: string; ref: string };
type Detail = {
  tool?: string;
  input?: Record<string, unknown> | null;
  output?: Record<string, unknown> | null;
  input_message?: "question" | "answer";
  output_message?: "question" | "answer";
};
export type Exchange = {
  question?: Message | null;
  answer?: Message | null;
  details?: Record<string, Detail>;
  legacy_attempts?: (Detail & { node: string; order: number; number: number })[];
};
export function useExchange(trace?: Trace) {
  const [result, set] = useState<{ trace: Trace; data: Exchange | null }>();
  useEffect(() => {
    if (!trace) return;
    let current = true;
    set(undefined);
    api<Exchange>({ action: "run-exchange", id: trace.id })
      .then((d) => {
        if (current) set({ trace, data: d });
      })
      .catch(() => {
        if (current) set({ trace, data: null });
      });
    return () => {
      current = false;
    };
  }, [trace]);
  return result && result.trace === trace ? result.data : undefined;
}
export function actionName(workflow: string, node: string) {
  if (workflow !== "gtm-flow") return node;
  const description = new Map([
    ["gtm-flow", "Validate message"],
    ["generate-response", "Generate response"],
    ["reply", "Prepare reply"],
  ]).get(node);
  return description ? description + " · " + node : node;
}
export function messageSpan(
  trace: Trace,
  role: "question" | "answer",
  ref: string,
) {
  const key = role === "question" ? "question_ref" : "reply_ref";
  const sameTrace = trace.spans.filter(
    (s) => !s.context.trace_id || s.context.trace_id === trace.trace_id,
  );
  const explicit = sameTrace.filter(
    (s) =>
      s.run_id === trace.id &&
      s.activity?.[key] === ref &&
      s.operation ===
        (role === "question" ? "agent360.dispatch" : "agent360.reply"),
  );
  if (explicit.length === 1) return explicit[0];
  if (explicit.length || !trace.trace_id) return;
  const roots = sameTrace.filter(
    (s) =>
      s.context.trace_id === trace.trace_id &&
      s.operation === "agent360.dispatch" &&
      s.run_id === trace.id &&
      s.trigger === "user_message" &&
      !s.parent_span_id,
  );
  if (roots.length !== 1) return;
  const root = roots[0];
  if (role === "question")
    return !root.activity?.question_ref ? root : undefined;
  const replies = sameTrace.filter((s) => s.operation === "agent360.reply");
  if (
    replies.length === 1 &&
    replies[0].context.trace_id === trace.trace_id &&
    !replies[0].activity?.reply_ref &&
    (!replies[0].run_id || replies[0].run_id === trace.id) &&
    replies[0].parent_span_id === root.context.span_id &&
    replies[0].outcome === "success" &&
    !sameTrace.some((s) => s.run_id && s.run_id !== trace.id)
  )
    return replies[0];
}
export function ExchangeView({
  trace,
  data,
  onSpan,
}: {
  trace: Trace;
  data?: Exchange | null;
  onSpan: (id: string) => void;
}) {
  const visits = trace.flow?.visits ?? [];
  const loops = visits.flatMap((v) => v.attempts.flatMap((a) => a.loops ?? []));
  const turns = loops.flatMap((l) => l.iterations);
  const tools = turns.flatMap((t) => t.tools);
  const extraTools = trace.spans.filter(
    (s) =>
      s.operation === "agent360.tool" &&
      !tools.some((t) => t.span_id === s.context.span_id),
  );
  const ids = new Set(trace.spans.map((s) => s.context.span_id));
  function action(text: ReactNode, span?: string) {
    return span && ids.has(span) ? (
      <button
        type="button"
        onClick={() => onSpan(span)}
        title="Inspect recorded span"
      >
        {text} ↗
      </button>
    ) : (
      <span>{text}</span>
    );
  }
  function message(role: "question" | "answer") {
    const m = data?.[role];
    const linked = m?.ref && messageSpan(trace, role, m.ref);
    return (
      <section>
        <h3>
          {action(
            role === "question" ? "Question" : "Final response",
            linked ? linked.context.span_id : undefined,
          )}
        </h3>
        {m?.text ? (
          <div className="exchange-text" tabIndex={0}>
            {m.text}
          </div>
        ) : (
          <small>
            {data === undefined
              ? "Checking message access…"
              : data === null
                ? "Message unavailable in this caller’s scope."
                : "No unambiguous retained text for this run."}
          </small>
        )}
      </section>
    );
  }
  return (
    <div className="exchange" aria-label="Run exchange" role="group">
      {message("question")}
      <section>
        <h3>Recorded actions</h3>
        {visits.length ? (
          <ol>
            {visits.map((v, i) => (
              <li key={i}>
                <strong>
                  {i + 1}. {actionName(trace.workflow, v.node)} ·{" "}
                  {v.status.replaceAll("_", " ")}
                </strong>
                {v.attempts.map((a) => (
                  <div key={a.number}>
                    {a.span_id &&
                      ids.has(a.span_id) &&
                      action(
                        "Attempt " + a.number + " · " + a.outcome,
                        a.span_id,
                      )}
                    {a.loops?.map((l, k) => (
                      <div key={k}>
                        <b>
                          {l.agent} · {l.finish.replaceAll("_", " ")}
                        </b>
                        {l.iterations.map((t, n) => (
                          <div key={n}>
                            <div>
                              {action(
                                "Model turn " +
                                  (n + 1) +
                                  " · " +
                                  (t.cached
                                    ? "cached"
                                    : t.replayed
                                      ? "replayed"
                                      : t.responded
                                        ? "responded"
                                        : "no recorded response") +
                                  " · " +
                                  t.model_ms +
                                  " ms",
                                t.span_ids?.at(-1),
                              )}
                            </div>
                            {(t.span_ids?.length ?? 0) > 1 &&
                              t.span_ids?.map((s, j) => (
                                <div key={s}>
                                  {action("Model attempt " + (j + 1), s)}
                                </div>
                              ))}
                            {t.tools.map((tool, j) => (
                              <div key={j}>
                                {action(
                                  "Tool " +
                                    (j + 1) +
                                    " · " +
                                    tool.name +
                                    " · " +
                                    (tool.succeeded ? "succeeded" : "failed") +
                                    " · " +
                                    tool.duration_ms +
                                    " ms",
                                  tool.span_id,
                                )}
                              </div>
                            ))}
                            {t.requested > t.tools.length && (
                              <small>
                                {t.requested - t.tools.length} requested calls
                                without recorded outcomes
                              </small>
                            )}
                          </div>
                        ))}
                      </div>
                    ))}
                  </div>
                ))}
              </li>
            ))}
          </ol>
        ) : (
          <small>No step history available.</small>
        )}
        {!tools.length &&
          extraTools.map((s) => (
            <div key={s.context.span_id}>
              {action(
                "Tool · " +
                  (s.activity?.tool ??
                    s.activity?.target ??
                    "Name unavailable") +
                  " · " +
                  s.outcome,
                s.context.span_id,
              )}
            </div>
          ))}
        {!tools.length && !extraTools.length && (
          <small>
            {!turns.length
              ? "Tool activity unavailable."
              : turns.every((t) => t.requested === 0 && t.responded)
                ? "0 tool calls recorded · No tools requested by the model."
                : "No completed tool calls recorded. Evidence may be incomplete."}
          </small>
        )}
        <small>No public plan recorded.</small>
        {!!turns.length &&
          !turns.some((t) => t.span_ids?.some((s) => ids.has(s))) && (
            <small>Exact model span links unavailable.</small>
          )}
      </section>
      {message("answer")}
    </div>
  );
}
