import { modelLabel } from "./ModelSelector";
import { Link, useSearch } from "@tanstack/react-router";
import { useState, useEffect } from "react";
import {
  agentTests,
  type Branch,
  type Thread,
  type Turn,
} from "../../api/playground";
export function Evidence({
  turn,
  branch: b,
  thread,
  trace,
  expanded = false,
}: {
  turn: Turn;
  branch: Branch;
  thread: Thread;
  trace: boolean;
  expanded?: boolean;
}) {
  const facts = (item: unknown) =>
    item == null ? "No recorded value" : JSON.stringify(item, null, 2);
  return (
    <div className="pg-evidence">
      <strong>
        {b.side} · {b.status}
      </strong>
      {b.reason && <p className="pg-warning">{b.reason}</p>}
      <small>
        {modelLabel(b.settings.model, thread.plan.identity.profiles)} ·{" "}
        {b.ms == null ? "Duration unavailable" : b.ms + " ms"}
      </small>
      <details open={expanded}>
        <summary>Effective instructions</summary>
        <pre>{b.settings.instructions}</pre>
      </details>
      {trace ? (
        <>
          <details open>
            <summary>Test trace</summary>
            {b.spans?.length ? (
              b.spans.map((span) => {
                const total = Math.max(
                  1,
                  ...b.spans!.map((s) => s.start + s.duration),
                );
                return (
                  <div key={span.name}>
                    <div className="pg-stage">
                      {span.name}
                      <small>
                        {span.duration < 1000
                          ? span.duration + " µs"
                          : (span.duration / 1000).toFixed(1) + " ms"}
                      </small>
                    </div>
                    <div className="pg-track">
                      <span
                        style={{
                          marginLeft: (100 * span.start) / total + "%",
                          width: (100 * span.duration) / total + "%",
                        }}
                      />
                    </div>
                  </div>
                );
              })
            ) : (
              <small>Recorded spans unavailable · isolated test</small>
            )}
          </details>
          <details open={expanded}>
            <summary>Execution events</summary>
            {b.events.map((e, i) => (
              <div className="pg-stage" key={i}>
                {e.stage}
                <small>{e.ms != null ? e.ms + " ms" : "—"}</small>
              </div>
            ))}
          </details>
          <details open={expanded}>
            <summary>Tools · {b.tools.length}</summary>
            {b.tools.join(", ") || "No tool calls"}
          </details>
          <details open={expanded}>
            <summary>Test memory</summary>Before<pre>{facts(b.before)}</pre>
            After<pre>{facts(b.after)}</pre>
          </details>
          <details open={expanded}>
            <summary>Request context</summary>
            <small>
              Up to {thread.plan.history} previous exchanges. Comparison
              branches require an explicit fork.
            </small>
            {!turn.prefix.length && (
              <small>
                {thread.plan.history
                  ? "No earlier completed single response in this context."
                  : "Conversation history is disabled."}
              </small>
            )}
            {turn.prefix.length === thread.plan.history &&
              thread.plan.history > 0 && (
                <small>Context limit reached. Older turns are excluded.</small>
              )}
            {turn.prefix.map(([q, a], i) => (
              <pre key={i}>
                User · {q}
                {"\n"}Agent · {a}
              </pre>
            ))}
            <pre>{turn.request.text}</pre>
          </details>
          <details open={expanded}>
            <summary>Usage & version</summary>
            <pre>{b.usage ? facts(b.usage) : "Usage unavailable"}</pre>
            {thread.plan.release} · Generation {thread.plan.generation}
            <small>
              {thread.plan.identity.pin?.release_id ||
                thread.plan.identity.build ||
                "Build evidence unavailable"}
            </small>
          </details>
        </>
      ) : (
        <p>Trace access is restricted.</p>
      )}
    </div>
  );
}
export function TestRun({ id }: { id: string }) {
  const q = useSearch({ from: "/_studio" });
  const [thread, set] = useState<Thread>(),
    [error, fail] = useState("");
  useEffect(() => {
    let current = true;
    set(undefined);
    fail("");
    const agent = q.component?.replace(/^agent\//, "");
    if (agent && q.thread)
      agentTests<Thread>({ op: "read", agent, thread: q.thread })
        .then((t) => {
          if (current) set(t);
        })
        .catch(() => {
          if (current) fail("This test is unavailable or expired.");
        });
    else fail("Missing test context.");
    return () => {
      current = false;
    };
  }, [id, q.thread, q.component]);
  const turn = thread?.turns.find((t) => t.request.event === q.turn),
    branch = turn?.branches.find((b) => b.id === id);
  return (
    <section className="workbench pg-report">
      <Link to="/agents" search={{ ...q, tab: "playground" }}>
        ← Return to reply
      </Link>
      <h1>Isolated test run</h1>
      {thread && turn && branch ? (
        <Evidence expanded thread={thread} turn={turn} branch={branch} trace />
      ) : (
        <p role="status">
          {error || (thread ? "No matching reply" : "Loading evidence…")}
        </p>
      )}
    </section>
  );
}
