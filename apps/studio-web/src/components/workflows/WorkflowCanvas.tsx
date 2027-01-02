import { useNavigate, useSearch } from "@tanstack/react-router";
import { Button, NativeSelect, NativeSelectOption } from "@accord360/ui";
import { WorkflowInspector } from "./WorkflowInspector";
import { BoundaryTime, VisitDetails } from "../runs/ExecutionInspector";
import type { executionPath } from "../../execution";
import type { Rights } from "../../api";
import { useEffect, useState, useMemo, useRef } from "react";
import {
  ReactFlow, Controls, Background, BaseEdge, Handle, Position, MarkerType,
  type Node, type Edge, type NodeProps, type EdgeProps, type ReactFlowInstance,
} from "@xyflow/react";
import ELK from "elkjs/lib/elk-api";
import workerUrl from "elkjs/lib/elk-worker.min.js?url";
import {
  Workflow, Bot, Wrench, GitBranch, Blocks, Split, Repeat2, Clock,
  Webhook, MessageSquare, ArrowRight, CornerDownLeft, CirclePlay, Flag,
} from "lucide-react";
import type { Topology, Step } from "./WorkflowView";
import { title } from "../../triggeredWorkflows";
import {
  branchLayout, dailySchedule, diagram, height, sequenceLayout, shortLabel, width,
  type Layout, type Route,
} from "./graphLayout";

const icons = {
  start: CirclePlay, end: Flag,
  message: MessageSquare, cron: Clock, webhook: Webhook, workflow: Workflow,
  agent: Bot, tool: Wrench, route: GitBranch, parallel: Split, loop: Repeat2,
  for_each: Repeat2, step: Blocks,
};
function stepName(step: Step) {
  return step.boundary?.name ?? title(step.entry?.name ?? step.id);
}
function nodeKind(step: Step, loop: boolean): keyof typeof icons {
  if (step.boundary) return step.boundary.position;
  if (step.entry) return step.entry.kind;
  if (loop) return "loop";
  const target = step.targets[0]?.split("/")[0];
  if (target === "agent" || target === "tool" || target === "workflow")
    return target;
  return step.mode === "next" || step.mode === "end" ? "step" : step.mode;
}
type CardNode = Node<
  { step: Step; start: boolean; legacy: boolean; kind: keyof typeof icons; state?: string; visits?: number },
  "step"
>;
function Card({ data: { step, start, legacy, kind, state, visits } }: NodeProps<CardNode>) {
  const Icon = icons[kind];
  if (step.boundary) return (
    <div className={"flow-card boundary " + kind} data-visit={state}>
      <Handle type="target" position={Position.Top} />
      <Icon size={23} />
      <div>
        <strong>{step.boundary.name}</strong>
        <small>{state ?? (kind === "start" ? "Workflow input" : "Workflow output")}</small>
      </div>
      {kind === "start" && <Handle type="source" position={Position.Bottom} />}
    </div>
  );
  const caption = kind === "cron"
    ? dailySchedule(step.entry?.value) ?? "Schedule"
    : kind === "loop" && step.repeat_limit
      ? "Loop · up to " + step.repeat_limit
      : title(kind);
  return (
    <div className={"flow-card " + kind} data-visit={state}>
      <Handle type="target" position={Position.Top} />
      <Icon size={20} />
      <div>
        <small>
          {state ? state + (visits && visits > 1 ? " · ×" + visits : "") : (
            <>
              {legacy && start ? "Start · " : ""}
              {caption}
              {legacy && step.mode === "end" ? " · End" : ""}
              {step.approval ? " · Review" : ""}
            </>
          )}
        </small>
        <strong title={step.id}>
          {step.builtin && "Built-in · "}
          {title(step.entry?.name ?? step.id)}
        </strong>
      </div>
      <Handle type="source" position={Position.Bottom} />
    </div>
  );
}

function RoutedEdge({ data, markerEnd, style, label }: EdgeProps<Edge<Route>>) {
  if (!data) return null;
  const path = data.points.map(({ x, y }, i) => (i ? "L" : "M") + x + " " + y).join(" ");
  return (
    <BaseEdge
      path={path}
      markerEnd={markerEnd}
      style={style}
      label={label}
      labelX={data.label?.x}
      labelY={data.label?.y}
      labelStyle={{ fontSize: 13, fontWeight: 600, fill: "var(--a360-text)" }}
      labelBgStyle={{ fill: "var(--a360-surface)", stroke: "var(--a360-border)" }}
      labelBgPadding={[7, 4]}
      labelBgBorderRadius={6}
    />
  );
}
const nodeTypes = { step: Card };
const edgeTypes = { routed: RoutedEdge };
const fitOptions = { padding: "8%" as const, maxZoom: 1.15 };

type CanvasProps = { graph: Topology } & (
  | { inspection?: undefined; rights: Rights; refresh: () => Promise<void>; open: (key: string) => void }
  | { inspection: ReturnType<typeof executionPath>; test: boolean }
);

export default function WorkflowCanvas(props: CanvasProps) {
  const { graph: source, inspection } = props;
  const [focused, setFocused] = useState<string | null>(null);
  const graph = useMemo(() => diagram(source), [source]);
  const flow = useRef<ReactFlowInstance<CardNode> | null>(null);
  const query = useSearch({ from: "/_studio" });
  const navigate = useNavigate();
  function setActive(id: string | null) {
    if (inspection) return setFocused(id);
    if (id)
      void navigate({ to: ".", search: { ...query, step: id }, replace: true });
  }
  const active = inspection ? focused ?? source.boundaries?.start.id ?? source.start : query.step;
  const name = (id: string) => {
    const step = graph.byId.get(id);
    return step ? stepName(step) : title(id);
  };
  const selected = graph.steps.find((step) => step.id === active) ?? graph.steps[0];
  const rows = inspection?.visits.get(selected.id) ?? [];
  const stateFor = (step: Step) => step.entry && props.inspection
    ? props.test ? "trigger bypassed" : "triggered"
    : inspection?.state(step.id);
  const taken = (link: (typeof graph.links)[number]) =>
    props.inspection && graph.steps.some(s => s.entry && s.id === link.source)
      ? !props.test : inspection?.picked(link.source, link.target, link.label);
  const next = graph.outgoing.get(selected.id) ?? [];
  const [layout, setLayout] = useState<Layout>();
  const [failed, setFailed] = useState(false);
  function focusStep() {
    const position = layout?.positions.get(selected.id);
    const view = flow.current;
    if (!position || !view) return;
    void view.setCenter(position.x + width / 2, position.y + height / 2, {
      zoom: Math.max(1, view.getZoom()),
    });
  }
  useEffect(() => {
    const simple = sequenceLayout(graph);
    setLayout(simple);
    setFailed(false);
    if (simple) return;
    const engine = new ELK({ workerUrl });
    let alive = true;
    branchLayout(graph, engine)
      .then((result) => { if (alive) setLayout(result); })
      .catch(() => { if (alive) setFailed(true); });
    return () => {
      alive = false;
      engine.terminateWorker();
    };
  }, [graph]);

  const nodes = graph.steps.map((step): CardNode => {
    const kind = nodeKind(step, graph.loops.has(step.id));
    return {
      id: step.id,
      type: "step",
      position: layout?.positions.get(step.id) ?? { x: 0, y: 0 },
      selected: step.id === selected.id,
      data: { step, start: source.start === step.id, legacy: !source.boundaries, kind,
        state: stateFor(step), visits: inspection?.visits.get(step.id)?.length },
      ariaLabel: [stepName(step), step.boundary ? "workflow boundary" : title(kind), stateFor(step)].filter(Boolean).join(" "),
      width,
      height,
    };
  });
  const edges = graph.links.map((link): Edge => {
    const route = layout?.routes.get(link.id);
    const picked = taken(link);
    const color = (inspection ? picked : link.returning) ? "var(--a360-accent)" : "var(--a360-muted)";
    return {
      id: link.id,
      source: link.source,
      target: link.target,
      type: route ? "routed" : "smoothstep",
      data: route,
      label: shortLabel(link.label),
      ariaLabel: [name(link.source), link.label, name(link.target)].filter(Boolean).join(" to "),
      markerEnd: { type: MarkerType.ArrowClosed, width: 16, height: 16, color },
      style: {
        stroke: color, strokeWidth: picked ? 3 : 2, strokeLinejoin: "round",
        opacity: picked === false ? 0.55 : 1,
        strokeDasharray: (inspection ? !picked : link.returning) ? "6 4" : undefined,
      },
    };
  });
  const paths = (
    <div className="flow-paths">
      <h3>Next steps</h3>
      {next.map(link => (
        <Button variant="ghost" key={link.id} onClick={() => setActive(link.target)}>
          {inspection && <span>{taken(link) ? "Taken" : "Not taken"}</span>}
          {link.label && <span>{link.label}</span>}
          {link.returning ? <CornerDownLeft size={15} /> : <ArrowRight size={15} />}
          {name(link.target)}
        </Button>
      ))}
    </div>
  );
  return (
    <div className="flow">
      <div className="flow-toolbar" data-execution={inspection ? true : undefined}>
        <label>
          Inspect step
          <NativeSelect
            value={selected.id}
            onChange={(e) => setActive(e.target.value)}
          >
            {graph.steps.map((n) => (
              <NativeSelectOption key={n.key} value={n.id}>
                {stepName(n)}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
        <Button size="sm" variant="secondary" onClick={focusStep} disabled={!layout}>
          Focus step
        </Button>
        <small>
          {source.nodes.length} {source.nodes.length === 1 ? "step" : "steps"} ·{" "}
          {inspection ? "Recorded plan" : source.entries?.length
            ? "Registered binding"
            : "Workflow definition"}
        </small>
      </div>
      <div className="workflow-grid">
        <div className="flow-map">
          {layout ? (
            <ReactFlow<CardNode>
              onInit={(instance) => { flow.current = instance; }}
              nodes={nodes}
              edges={edges}
              nodeTypes={nodeTypes}
              edgeTypes={edgeTypes}
              fitView
              fitViewOptions={fitOptions}
              minZoom={0.08}
              nodesDraggable={false}
              nodesConnectable={false}
              deleteKeyCode={null}
              onNodeClick={(_, node) => setActive(node.id)}
              onNodesChange={(changes) => {
                for (const change of changes)
                  if (change.type === "select" && change.selected)
                    setActive(change.id);
              }}
            >
              <Controls
                fitViewOptions={fitOptions}
                showInteractive={false}
              />
              <Background gap={20} />
            </ReactFlow>
          ) : failed ? (
            "Layout unavailable. Inspect steps above."
          ) : (
            "Arranging steps…"
          )}
        </div>
        <div
          role="region"
          aria-label="Node inspector"
          className="node-inspector"
          key={selected.key}
        >
          {selected.boundary ? (
            <>
              <h3>SDK built-in · {stateFor(selected) ?? "Workflow boundary"}</h3>
              <h2>{selected.boundary.name}</h2>
              {selected.boundary.position === "start" ? (
                <>
                  {inspection && (
                    <BoundaryTime
                      value={inspection.flow.started_ms}
                      fallback={inspection.flow.status === "queued" ? "Queued" : "Time unavailable"}
                    />
                  )}
                  <p>The first step receives the workflow input.</p>
                  {next.length > 0 && paths}
                </>
              ) : (
                <>
                  {inspection && (
                    <BoundaryTime
                      value={inspection.flow.ended_ms}
                      fallback={inspection.terminal ? "Time unavailable" : "Pending"}
                    />
                  )}
                  <p>{inspection?.terminal && inspection.flow.status !== "succeeded"
                    ? "The run stopped before a step returned the workflow result."
                    : "The workflow returns the result of the selected terminal step."}</p>
                  {!!source.boundaries?.exits.length && (
                    <div className="flow-paths">
                      <h3>Terminal steps</h3>
                      {source.boundaries.exits.map(id => (
                        <Button key={id} variant="ghost" onClick={() => setActive(id)}>
                          {inspection && <span>{inspection.picked(id, selected.id) ? "Taken" : "Not taken"}</span>}
                          {name(id)}
                        </Button>
                      ))}
                    </div>
                  )}
                </>
              )}
              {!props.inspection && props.rights.full_catalog && (
                <Button variant="secondary" onClick={() => props.open(selected.key)}>
                  View built-in step
                </Button>
              )}
            </>
          ) : props.inspection ? (
            <>
              <h3>{stateFor(selected)}</h3>
              <h2>{title(selected.entry?.name ?? selected.id)}</h2>
              {selected.entry ? (
                <p>{props.test ? "The test ran the workflow directly." : "This trigger started the run."}</p>
              ) : rows.length ? <VisitDetails visits={rows} messages={props.inspection.messages} /> :
                <p>No recorded visit to this step.</p>}
              {next.length > 0 && paths}
            </>
          ) : selected.entry ? (
            <>
              <h3>{selected.entry.kind} · Registered</h3>
              <h2>{title(selected.entry.name)}</h2>
              {selected.entry.url && (
                <>
                  <p>POST</p>
                  <pre>{selected.entry.url}</pre>
                  <p>
                    Authentication ·{" "}
                    {selected.entry.auth ?? "Not specified by server"}
                  </p>
                </>
              )}
              {selected.entry.kind === "message" && (
                <p>Routed internally from a user conversation.</p>
              )}
              {selected.entry.value && (
                <>
                  <p>{dailySchedule(selected.entry.value) ?? "Schedule · UTC"}</p>
                  <details>
                    <summary>Cron expression</summary>
                    <pre>{selected.entry.value}</pre>
                  </details>
                </>
              )}
              <Button
                variant="secondary"
                onClick={() => props.open("trigger/" + selected.entry?.name)}
              >
                Trigger settings
              </Button>
            </>
          ) : (
            <WorkflowInspector
              step={selected}
              loop={graph.loops.has(selected.id)}
              open={props.open}
              rights={props.rights}
              refresh={props.refresh}
            >
              {next.length > 0 && paths}
            </WorkflowInspector>
          )}
          {!inspection && selected.entry && next.length > 0 && paths}
          {selected.join && graph.outgoing.has(selected.join) && (
            <Button variant="ghost" onClick={() => setActive(selected.join)}>
              {selected.iteration ? "Collect" : "Join"} → {title(selected.join)}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
