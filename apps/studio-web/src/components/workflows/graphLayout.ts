import type { ELK, ElkNode, ElkPoint } from "elkjs/lib/elk-api";
import type { Step, Topology } from "./WorkflowView";

export const width = 232;
export const height = 80;
export type Link = {
  id: string;
  source: string;
  target: string;
  label: string;
  returning: boolean;
};
export type Route = { points: ElkPoint[]; label?: ElkPoint };
export type Layout = {
  positions: Map<string, ElkPoint>;
  routes: Map<string, Route>;
};

export function dailySchedule(value?: string) {
  const match = /^0 (\d{1,2}) (\d{1,2}) \* \* \*$/.exec(value?.trim() ?? "");
  if (!match || Number(match[1]) > 59 || Number(match[2]) > 23) return;
  return "Daily at " + match[2].padStart(2, "0") + ":" + match[1].padStart(2, "0") + " UTC";
}

export function diagram(source: Topology) {
  const boundaries = source.boundaries;
  const firstStep = boundaries?.start.id ?? source.start;
  const ids = new Set(source.nodes.map(n => n.id));
  const entries = (source.entries ?? []).map((entry): Step => {
    let id = "trigger:" + entry.name;
    while (ids.has(id)) id += "_";
    ids.add(id);
    return {
      id, key: id, entry, targets: [],
      edges: firstStep ? [{ to: firstStep, label: "" }] : [],
      mode: "next", join: null, approval: false,
    };
  });
  // The SDK owns the entry and exits. A terminal branch inside a parallel
  // block is not necessarily a workflow exit. Never infer exits from layout.
  const all: Step[] = [...entries];
  if (boundaries) {
    const { start, end, entry, exits } = boundaries;
    const terminal = new Set(exits);
    all.push({
      id: start.id, key: "builtin/" + start.definition, targets: [],
      boundary: { ...start, position: "start" }, mode: "next", join: null,
      approval: false, edges: entry ? [{ to: entry, label: "" }] : [],
    });
    for (const step of source.nodes) {
      all.push(terminal.has(step.id) ? {
        ...step, edges: [...step.edges, { to: end.id, label: "" }],
      } : step);
    }
    all.push({
      id: end.id, key: "builtin/" + end.definition, targets: [],
      boundary: { ...end, position: "end" }, mode: "end", join: null,
      approval: false, edges: [],
    });
  } else {
    all.push(...source.nodes);
  }
  const byId = new Map(all.map((step) => [step.id, step]));
  const loops = new Map<string, string>();
  const collectors = new Map<string, string>();
  for (const step of all) {
    if (step.iteration && step.join && step.edges.length === 1)
      collectors.set(step.edges[0].to, step.join);
    if (step.mode !== "route" || step.edges.length !== 2 ||
        !step.edges.every(({ to }) => byId.has(to))) continue;
    // A loop body has one unconditional edge back to this decision.
    const bodies = step.edges.filter(({ to }) => {
      const body = byId.get(to);
      return body?.mode === "next" && body.edges.length === 1 &&
        body.edges[0].to === step.id;
    });
    if (bodies.length === 1) loops.set(step.id, bodies[0].to);
  }

  const links: Link[] = [];
  const outgoing = new Map<string, Link[]>();
  for (const step of all) {
    const next: Link[] = [];
    outgoing.set(step.id, next);
    for (const { to, label } of step.edges) {
      if (!byId.has(to)) continue;
      const returning = loops.get(to) === step.id;
      const body = loops.get(step.id);
      const reason = returning ? "Recheck" : body === to ? "Repeat" :
        body ? "Done" : collectors.get(step.id) === to ? "Collect" : "";
      const link = {
        id: "link:" + links.length,
        source: step.id,
        target: to,
        label: label && label !== to ? label : reason,
        returning,
      };
      next.push(link);
      links.push(link);
    }
  }

  // Follow execution order even when the server returns an alphabetical registry.
  const steps: Step[] = [];
  const seen = new Set<string>();
  const first = entries[0]?.id ?? firstStep;
  const pending = first && byId.has(first) ? [first] : [];
  for (let i = 0; i < pending.length; i++) {
    const id = pending[i];
    if (seen.has(id)) continue;
    seen.add(id);
    steps.push(byId.get(id)!);
    const body = loops.get(id);
    if (body) pending.push(body);
    for (const link of outgoing.get(id)!)
      if (link.target !== body) pending.push(link.target);
  }
  for (const step of all) if (!seen.has(step.id)) steps.push(step);
  return { steps, loops, links, outgoing, first, byId };
}
type Diagram = ReturnType<typeof diagram>;

// Simple sequences have one vertical path. Give each loop its own side lane
// with two separate horizontal connectors. Never drop other branches to fit.
export function sequenceLayout(graph: Diagram): Layout | undefined {
  const positions = new Map<string, ElkPoint>();
  const routes = new Map<string, Route>();
  let current = graph.first;
  let y = 0;
  while (current && graph.outgoing.has(current)) {
    if (positions.has(current)) return;
    positions.set(current, { x: 0, y });
    const body = graph.loops.get(current);
    const next = graph.outgoing.get(current)!;
    if (body) {
      if (positions.has(body)) return;
      const forward = next.find((link) => link.target === body)!;
      const back = graph.outgoing.get(body)![0];
      const gap = Math.max(144, Math.max(shortLabel(forward.label).length, shortLabel(back.label).length) * 9 + 52);
      const x = width + gap;
      positions.set(body, { x, y });
      for (const link of [forward, back]) {
        const lane = y + height / 2 + (link.returning ? 18 : -18);
        const left = { x: width, y: lane }, right = { x, y: lane };
        routes.set(link.id, {
          points: link.returning ? [right, left] : [left, right],
          label: { x: width + gap / 2, y: lane },
        });
      }
    }
    const down = next.filter((link) => link.target !== body);
    if (down.length > 1) return;
    if (!down.length) break;
    const edge = down[0];
    const start = { x: width / 2, y: y + height };
    y = start.y + (edge.label ? 66 : 48);
    routes.set(edge.id, {
      points: [start, { x: start.x, y }],
      label: { x: start.x, y: (start.y + y) / 2 },
    });
    current = edge.target;
  }
  if (positions.size === graph.steps.length && routes.size === graph.links.length)
    return { positions, routes };
}

export function shortLabel(label: string) {
  return label.length > 26 ? label.slice(0, 25) + "…" : label;
}

export async function branchLayout(graph: Diagram, engine: ELK): Promise<Layout> {
  const plan: ElkNode = {
    id: "workflow:root",
    layoutOptions: {
      "elk.algorithm": "layered",
      "elk.direction": "DOWN",
      "elk.edgeRouting": "ORTHOGONAL",
      "elk.spacing.nodeNode": "54",
      "elk.spacing.edgeNode": "22",
      "elk.layered.spacing.nodeNodeBetweenLayers": "64",
      "elk.layered.spacing.edgeNodeBetweenLayers": "22",
      "elk.layered.spacing.edgeEdgeBetweenLayers": "18",
    },
    children: graph.steps.map(({ id }) => ({ id, width, height })),
    edges: graph.links.map(({ id, source, target, label }) => ({
      id, sources: [source], targets: [target],
      labels: label ? [{
        text: shortLabel(label), width: 22 + shortLabel(label).length * 9, height: 26,
        layoutOptions: { "elk.edgeLabels.placement": "CENTER" },
      }] : [],
    })),
  };
  const result = await engine.layout(plan);
  const positions = new Map<string, ElkPoint>();
  const routes = new Map<string, Route>();
  for (const node of result.children ?? [])
    positions.set(node.id, { x: node.x ?? 0, y: node.y ?? 0 });
  for (const edge of result.edges ?? []) {
    const section = edge.sections?.[0];
    if (!section) continue;
    const box = edge.labels?.[0];
    routes.set(edge.id, {
      points: [section.startPoint, ...(section.bendPoints ?? []), section.endPoint],
      label: box?.x != null && box.y != null
        ? { x: box.x + (box.width ?? 0) / 2, y: box.y + (box.height ?? 0) / 2 }
        : undefined,
    });
  }
  if (positions.size !== graph.steps.length) throw Error("Incomplete layout");
  return { positions, routes };
}
