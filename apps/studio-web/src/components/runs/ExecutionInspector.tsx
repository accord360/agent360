import { lazy, Suspense, useMemo } from "react";
import type { Exchange } from "./Exchange";
import type { AgentLoop, ExecutionFlow, Visit } from "../../execution";
import { executionPath } from "../../execution";
import { title } from "../../triggeredWorkflows";
import "./Inspection.css";

const Canvas = lazy(() => import("../workflows/WorkflowCanvas"));
const words = (text: string) => text.replaceAll("_", " ");

function Loop({ loop }: { loop: AgentLoop }) {
  return (
    <section className="agent-iterations">
      <div className="inspect-heading">
        <strong>{title(loop.agent)}</strong>
        <span>{loop.iterations.length} iterations · {words(loop.finish)}</span>
      </div>
      {!loop.iterations.length && <p>Stopped before the first model request.</p>}
      <ol>
        {loop.iterations.map((turn, i) => (
          <li key={i}>
            <div className="inspect-heading">
              <strong>Iteration {i + 1}</strong>
              <span>{turn.cached ? "Cache hit" : turn.replayed ? "Replayed" :
                turn.model_ms + " ms · model"}</span>
            </div>
            <p>{turn.model}{turn.attempts > 1 && " · " + (turn.attempts - 1) + " retries"}</p>
            {!turn.responded && <p>No valid model response recorded.</p>}
            {turn.tools.map((tool, j) => (
              <div className="loop-tool" key={j}>
                <code>{tool.name}</code>
                <span data-outcome={tool.succeeded ? "passed" : "failed"}>
                  {tool.succeeded ? "Succeeded" : "Failed"} · {tool.duration_ms} ms
                </span>
              </div>
            ))}
            {turn.requested > turn.tools.length &&
              <p>{turn.requested - turn.tools.length} requested tool calls did not run.</p>}
            <strong>{i + 1 < loop.iterations.length ? "Continued to next iteration" :
              loop.finish === "completed" ? "Returned answer" : "Stopped · " + words(loop.finish)}</strong>
          </li>
        ))}
      </ol>
    </section>
  );
}

type Messages = ReturnType<typeof executionPath>["messages"];

function AttemptValues({ input, output }: ReturnType<Messages>) {
  const value = (text?: string) => text == null
    ? <small>Unavailable · not recorded or withheld</small>
    : text === "" ? <small>Empty text</small> : text;
  return (
    <dl className="attempt-values">
      <dt>Input</dt><dd>{value(input)}</dd>
      <dt>Output</dt><dd>{value(output)}</dd>
    </dl>
  );
}

export function VisitDetails({ visits, messages }: { visits: Visit[]; messages: Messages }) {
  return visits.map(v => (
    <section key={v.order} className="visit">
      <strong>#{v.order + 1} · {words(v.status)}</strong>
      {v.approval && <p>Approval · {v.approval}</p>}
      {v.targets.length > 0 && <p>{v.edge || "Next"} → {v.targets.map(title).join(", ")}</p>}
      {!v.attempts.length && <p>No attempt recorded.</p>}
      {v.attempts.map(a => (
        <div key={a.number}>
          <p>Attempt {a.number} · {words(a.outcome)}
            {a.end != null && " · " + Math.max(0, a.end - a.start) + " ms"}</p>
          <small>{new Date(a.start).toLocaleString()}</small>
          <AttemptValues {...messages(v, a)} />
          {a.loops.map((loop, i) => <Loop loop={loop} key={i} />)}
        </div>
      ))}
    </section>
  ));
}

export function BoundaryTime({ value, fallback }: { value?: number | null; fallback: string }) {
  if (value == null) return <span>{fallback}</span>;
  const date = new Date(value);
  return <time dateTime={date.toISOString()} title={date.toISOString()}>
    {date.toLocaleString(undefined, {
      month: "short", day: "numeric", hour: "2-digit", minute: "2-digit",
      second: "2-digit", fractionalSecondDigits: 3, hour12: false,
    })}
  </time>;
}

export function ExecutionInspector({ flow, exchange, agent, trigger, test = false }: {
  flow?: ExecutionFlow;
  exchange?: Exchange | null;
  agent?: string;
  trigger?: NonNullable<import("../workflows/WorkflowView").Topology["entries"]>[number];
  test?: boolean;
}) {
  const inspection = useMemo(() => flow && executionPath(flow, exchange), [flow, exchange]);
  const graph = useMemo(() => {
    if (!flow?.graph) return;
    // Trigger names come from the selected binding, never a sibling route.
    return trigger ? { ...flow.graph, entries: [trigger] } : flow.graph;
  }, [flow, trigger]);
  if (!flow || !inspection) return <p>No execution detail was recorded. Older harnesses may only have trace events.</p>;
  if (agent) {
    const loops = [
      ...(flow.loops ?? []),
      ...flow.visits.flatMap(v => v.attempts.flatMap(a => a.loops)),
    ].filter(loop => loop.agent === agent);
    return (
      <section aria-label="Agent loop">
        <h3>Agent loop</h3>
        {loops.length ? loops.map((loop, i) => <Loop loop={loop} key={i} />) :
          <p>No loop iterations were recorded for this agent. Check the trace for available events.</p>}
      </section>
    );
  }
  return (
    <section aria-label="Workflow execution">
      <div className="inspect-heading">
        <h3>Execution path</h3>
        <small>{inspection.visits.size} of {graph?.nodes.length ?? "?"} steps visited · {flow.visits.length} visits</small>
      </div>
      {graph?.boundaries && (
        <div className="workflow-times">
          <div><strong>{graph.boundaries.start.name}</strong>
            <BoundaryTime value={flow.started_ms} fallback={flow.status === "queued" ? "Queued" : "Time unavailable"} />
          </div>
          <div><strong>{graph.boundaries.end.name}</strong>
            <BoundaryTime value={flow.ended_ms} fallback={inspection.terminal ? "Time unavailable" : "Pending"} />
          </div>
          {flow.status && <span>{words(flow.status)}</span>}
        </div>
      )}
      {graph?.nodes.length ? (
        <>
          <div className="execution-key">
            <span>Selected path</span><span>Unselected path</span>
            <small>Choose a step to inspect its visits and attempts.</small>
          </div>
          <Suspense fallback={<p>Loading graph…</p>}>
            <Canvas graph={graph} inspection={inspection} test={test} />
          </Suspense>
        </>
      ) : (
        <>
          <p>The saved plan is unavailable. Showing recorded visits only.</p>
          {flow.visits.map(v => <div key={v.order}><h4>{title(v.node)}</h4><VisitDetails visits={[v]} messages={inspection.messages} /></div>)}
        </>
      )}
    </section>
  );
}
