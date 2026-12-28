import type { Topology } from "./components/workflows/WorkflowView";

export type AgentLoop = {
  agent: string;
  finish: string;
  iterations: {
    model: string;
    attempts: number;
    replayed: boolean;
    cached: boolean;
    responded: boolean;
    model_ms: number;
    requested: number;
    tools: { name: string; succeeded: boolean; duration_ms: number }[];
  }[];
};
export type Visit = {
  order: number;
  node: string;
  status: string;
  approval?: string | null;
  targets: string[];
  edge?: string | null;
  attempts: {
    number: number;
    start: number;
    end?: number | null;
    outcome: string;
    loops: AgentLoop[];
  }[];
};
export type ExecutionFlow = {
  started_ms?: number | null;
  ended_ms?: number | null;
  exit?: string | null;
  graph?: Topology | null;
  visits: Visit[];
  status?: string;
  loops?: AgentLoop[];
};

export function executionPath(flow: ExecutionFlow) {
  const visits = new Map<string, Visit[]>();
  for (const visit of flow.visits) {
    if (!visits.has(visit.node)) visits.set(visit.node, []);
    visits.get(visit.node)!.push(visit);
  }
  const skipped = new Set<string>();
  for (const node of flow.graph?.nodes ?? []) {
    const records = visits.get(node.id);
    if (node.mode !== "route" || !records?.some(v => v.targets.length)) continue;
    for (const { to } of node.edges)
      if (!records.some(v => v.targets.includes(to))) skipped.add(to);
  }
  const bounds = flow.graph?.boundaries;
  const terminal = ["succeeded", "failed", "cancelled"].includes(flow.status ?? "");
  const started = flow.started_ms != null || visits.size > 0;
  function state(id: string) {
    if (id === bounds?.start.id)
      return started ? "started" : flow.status === "queued" ? "queued" : "unknown";
    if (id === bounds?.end.id)
      return terminal ? flow.status! : "pending";
    const rows = visits.get(id);
    if (!rows) return flow.status === "succeeded" || skipped.has(id) ? "skipped" : "not reached";
    const last = rows[rows.length - 1];
    if (last.approval === "Denied") return "denied";
    if (last.approval === "Pending") return "awaiting approval";
    if (last.attempts.at(-1)?.outcome === "failed") return "failed";
    return last.status.replaceAll("_", " ");
  }
  function picked(from: string, to: string, label?: string) {
    if (bounds && from === bounds.start.id) return bounds.entry === to && visits.has(to);
    if (bounds && to === bounds.end.id)
      return flow.status === "succeeded" && flow.exit === from;
    return !!visits.get(from)?.some(v =>
      v.targets.includes(to) && (!v.edge || !label || v.edge === label));
  }
  return { visits, state, picked, started, terminal, flow };
}
