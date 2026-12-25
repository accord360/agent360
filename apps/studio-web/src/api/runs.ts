import { api } from "./index";

export type Run = {
  duration_ms?: number | null;
  time_from_attempt?: boolean;
  source?: string | null;
  failed_step?: string;
  reason?: string;
  diagnostic?: {
    operation: string;
    outcome: string;
    reason: string;
    span: string;
  };
  created_ms?: number | null;
  trace_id?: string | null;
  id: string;
  status: string;
  workflow: string;
  agent: string | null;
  generation: number;
  release: string;
  parent?: string;
};
type Span = {
  reason?: string;
  context: { span_id: string };
  parent_span_id: string | null;
  operation: string;
  outcome: string;
  started_ms: number;
  duration_seconds: number;
};
export type Trace = Run & {
  pinned_settings?:
    | { commit: string; settings: string; limits: Record<string, number> }
    | { unavailable: true }
    | null;
  attempts?: {
    node: string;
    number: number;
    outcome: string;
    start: number;
    end?: number;
  }[];
  stores?: {
    spans: number;
    traces: boolean;
    logs: number | null;
  };
  controls?: {
    node: string;
    status: string;
    edge?: string;
    target?: string;
    total?: number;
    completed?: number;
    join?: string;
    branches?: { id: string; status?: string; attempts: number }[];
  }[];
  messaging?: {
    audience: string;
    input?: string;
    format?: string;
    requested?: string;
    effective?: string;
    reason?: string;
    children?: string[];
  };
  trace_id: string | null;
  spans: Span[];
  steps?: Record<
    string,
    { version: string; references: string[]; effect: string }
  >;
  logs?: Array<{
    time_ms?: number;
    time?: string;
    reason?: string;
    event: string;
    span_id: string;
    run_id?: string;
    operation: string;
    outcome: string;
  }>;
  metrics?: Array<{
    exemplar?: { span_id: string };
    operation: string;
    outcome: string;
    trigger?: string;
    count: number;
    duration_seconds: number;
  }>;
  events: Array<{ sequence: number; step: string; status: string }>;
};

export function listRuns(base = 0) {
  return api<{ runs: Run[]; next?: number }>({ action: "runs", base });
}
export function inspectRun(id: string) {
  return api<Trace>({ action: "trace", id });
}
export function runEvents(id: string, base: number) {
  return api<Trace["events"]>({ action: "run-events", id, base });
}
