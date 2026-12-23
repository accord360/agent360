import { useNavigate, useSearch } from "@tanstack/react-router";
import { NativeSelect, NativeSelectOption } from "@accord360/ui";
import { WorkflowInspector } from "./WorkflowInspector";
import type { Rights } from "../../api";
import { Clock, Webhook, MessageSquare } from "lucide-react";
import { useEffect, useState, useMemo } from "react";
import {
  ReactFlow,
  Controls,
  Background,
  Handle,
  Position,
  MarkerType,
  type Node,
  type Edge,
  type NodeProps,
} from "@xyflow/react";
import ELK from "elkjs/lib/elk-api";
import workerUrl from "elkjs/lib/elk-worker.min.js?url";
import {
  Workflow,
  Bot,
  Wrench,
  GitBranch,
  Blocks,
  Split,
  Repeat2,
  ExternalLink,
} from "lucide-react";
import { Button } from "@accord360/ui";
import type { Topology, Step } from "./WorkflowView";

const icons = {
  message: MessageSquare,
  cron: Clock,
  webhook: Webhook,
  workflow: Workflow,
  agent: Bot,
  tool: Wrench,
  route: GitBranch,
  parallel: Split,
  for_each: Repeat2,
  step: Blocks,
};
type CardNode = Node<
  { step: Step; start: boolean; kind: keyof typeof icons },
  "step"
>;
import { title } from "../../triggeredWorkflows";
function Card({ data: { step, start, kind } }: NodeProps<CardNode>) {
  const Icon = icons[kind];
  return (
    <div className={"flow-card " + kind}>
      <Handle type="target" position={Position.Top} />
      <Icon size={19} />
      <div>
        <small>
          {start ? "Start · " : ""}
          {kind === "for_each" ? "For Each" : title(kind)}
          {step.mode === "end" ? " · End" : ""}
          {step.approval ? " · Review" : ""}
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
const nodeTypes = { step: Card };
const width = 218,
  height = 70;
type Layout = { nodes: CardNode[]; edges: Edge[] };
export default function WorkflowCanvas({
  graph: source,
  rights,
  refresh,
  open,
}: {
  graph: Topology;
  rights: Rights;
  refresh: () => Promise<void>;
  open: (key: string) => void;
}) {
  const graph = useMemo(() => {
    const entries = source.entries ?? [];
    const nodes = entries.map((entry): Step => {
      const id = "trigger:" + entry.name;
      return {
        id,
        key: id,
        entry,
        targets: [],
        edges: source.start ? [{ to: source.start, label: "" }] : [],
        mode: "next",
        join: null,
        approval: false,
      };
    });
    return { ...source, nodes: [...nodes, ...source.nodes] };
  }, [source]);
  const query = useSearch({ from: "/_studio" });
  const navigate = useNavigate();
  const active =
    query.step ?? (source.entries?.length ? graph.nodes[0]?.id : source.start);
  function setActive(id: string | null) {
    if (id)
      void navigate({ to: ".", search: { ...query, step: id }, replace: true });
  }
  const selected = graph.nodes.find((s) => s.id === active) ?? source.nodes[0];
  const [layout, setLayout] = useState<Layout>();
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let alive = true;
    const engine = new ELK({ workerUrl });
    const visible = new Set(graph.nodes.map((n) => n.id));
    const edges: Edge[] = [];
    const collectors = new Map(
      graph.nodes
        .filter((n) => n.iteration && n.join && n.edges.length === 1)
        .map((n) => [n.edges[0].to, n.join]),
    );
    for (const n of graph.nodes) {
      for (const { to, label } of n.edges) {
        if (!visible.has(to)) continue;
        edges.push({
          id: "e" + edges.length,
          source: n.id,
          target: to,
          type: "smoothstep",
          label: label
            ? title(label)
            : collectors.get(n.id) === to
              ? "Collect"
              : undefined,
          markerEnd: {
            type: MarkerType.ArrowClosed,
            width: 18,
            height: 18,
            color: "var(--a360-muted)",
          },
          style: { stroke: "var(--a360-muted)", strokeWidth: 1.6 },
          labelStyle: { fontSize: 12, fill: "var(--a360-text)" },
          labelBgStyle: { fill: "var(--a360-surface)" },
        });
      }
    }
    setLayout(undefined);
    setFailed(false);
    engine
      .layout({
        id: "root",
        layoutOptions: {
          "elk.algorithm": "layered",
          "elk.direction": "DOWN",
          "elk.spacing.nodeNode": "48",
          "elk.layered.spacing.nodeNodeBetweenLayers": "66",
        },
        children: graph.nodes.map(({ id }) => ({ id, width, height })),
        edges: edges.map((e) => ({
          id: e.id,
          sources: [e.source],
          targets: [e.target],
        })),
      })
      .then((result) => {
        if (!alive) return;
        const positions = new Map(
          result.children?.map((n) => [n.id, { x: n.x ?? 0, y: n.y ?? 0 }]),
        );
        const nodes = graph.nodes.map((step): CardNode => {
          const target = step.targets[0]?.split("/")[0];
          const kind = step.entry
            ? step.entry.kind
            : target === "agent" || target === "workflow" || target === "tool"
              ? target
              : step.mode === "for_each" ||
                  step.mode === "route" ||
                  step.mode === "parallel"
                ? step.mode
                : "step";
          return {
            id: step.id,
            type: "step",
            position: positions.get(step.id)!,
            data: { step, start: graph.start === step.id, kind },
            ariaLabel: step.id + " " + kind,
            width,
            height,
          };
        });
        setLayout({ nodes, edges });
      })
      .catch(() => {
        if (alive) setFailed(true);
      });
    return () => {
      alive = false;
      engine.terminateWorker();
    };
  }, [graph]);
  return (
    <div className="flow">
      <div className="flow-toolbar">
        <label>
          Inspect step
          <NativeSelect
            value={selected.id}
            onChange={(e) => setActive(e.target.value)}
          >
            {graph.nodes.map((n) => (
              <NativeSelectOption key={n.key} value={n.id}>
                {title(n.entry?.name ?? n.id)}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
        <small>
          {source.nodes.length} {source.nodes.length === 1 ? "step" : "steps"} ·{" "}
          {source.entries?.length
            ? "Registered binding"
            : "Workflow definition"}
        </small>
      </div>
      <div className="workflow-grid">
        <div className="flow-map">
          {layout ? (
            <ReactFlow<CardNode>
              nodes={layout.nodes.map((n) => ({
                ...n,
                selected: n.id === selected.id,
              }))}
              edges={layout.edges}
              nodeTypes={nodeTypes}
              fitView
              fitViewOptions={{ padding: "6%", maxZoom: 1.15 }}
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
                fitViewOptions={{ padding: "6%", maxZoom: 1.15 }}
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
          {selected.entry ? (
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
                  <p>Schedule · UTC</p>
                  <pre>{selected.entry.value}</pre>
                </>
              )}
              <Button
                variant="secondary"
                onClick={() => open("trigger/" + selected.entry?.name)}
              >
                Trigger settings
              </Button>
            </>
          ) : (
            <WorkflowInspector
              step={selected}
              open={open}
              rights={rights}
              refresh={refresh}
            />
          )}
          {!!selected.edges.length && (
            <>
              <h3>Next steps</h3>
              {selected.edges.map(({ to, label }) => (
                <Button
                  variant="ghost"
                  key={label + to}
                  onClick={() => setActive(to)}
                >
                  {label && label !== to ? label : ""} → {title(to)}
                </Button>
              ))}
            </>
          )}
          {selected.join && (
            <Button variant="ghost" onClick={() => setActive(selected.join)}>
              {selected.iteration ? "Collect" : "Join"} → {title(selected.join)}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
