import { api } from "./index";

export type Run = {
  conversation_id?: string;
  agents?: string[];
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
  started_ms?: number | null;
  ended_ms?: number | null;
  trace_id?: string | null;
  id: string;
  status: string;
  workflow: string;
  agent: string | null;
  generation: number;
  release: string;
  parent?: string;
};
export type Activity = {
  target?: string;
  turn?: number;
  attempt?: number;
  call?: number;
  tool?: string;
  question_ref?: string;
  reply_ref?: string;
};
export type Span = {
  key_step?: boolean;
  key_step_source?: "legacy" | "recorded";
  attributes?: Record<string, string | number | boolean>;
  resource?: Record<string, string | number | boolean>;
  withheld?: { span?: number; events?: number; resource?: number };
  activity?: Activity;
  trigger?: string;
  run_id?: string;
  execution_id?: string;
  events?: { name: string; time_us?: number; reason?: string }[];
  count?: number;
  link?: { trace_id: string; span_id: string };
  workspace?: {
    lease: string;
    operation: string;
    consumer: string;
    adapter: string;
    bytes: number;
    cleanup: string;
  } | null;
  reason?: string;
  context: { span_id: string; trace_id?: string; sampled?: boolean };
  parent_span_id: string | null;
  operation: string;
  outcome: string;
  started_us?: number;
  started_ms: number;
  duration_seconds: number;
};
export type ReleasePin = {
  workspace: { tenant: string; project: string; environment: string };
  application: string;
  release_id: string;
  generation: number;
  reviewed: boolean;
  repository: string | null;
  root: string | null;
  evidence: {
    commit: string | null;
    state:
      | "clean"
      | "unknown"
      | { dirty: Record<"staged" | "unstaged" | "untracked", boolean> };
  };
  manifest: string;
  artifact: string;
  settings: string;
  configuration: string;
};
export type Execution =
  | { status: "unknown" }
  | {
      status: "recorded";
      recorded: ReleasePin;
      execution_id?: string;
      active: {
        release_id: string;
        generation: number;
        worker?: "local" | "retained" | "blocked" | "ready";
        state?: ReleasePin["evidence"]["state"];
        commit: string | null;
      } | null;
      graph: {
        workflow: string;
        revision: string;
        resources: Record<string, string>;
        nodes: Record<
          string,
          {
            placement: string;
            revision: string;
            inline: boolean;
            targets: Record<string, string>;
          }
        >;
      } | null;
      sources: Record<string, string[]> | null;
    };
export type Trace = Run & {
  service_metrics?: import("./metrics").HarnessMetrics;
  flow?: import("../execution").ExecutionFlow;
  access?:
    | { unavailable: true }
    | {
        mode: string;
        waiting: boolean;
        assignments: {
          service: string;
          operation: string;
          path: string[];
          source: string;
        }[];
      };
  execution?: Execution;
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
    activity?: Activity;
    message?: string;
    severity?: string;
    trigger?: string;
    duration_seconds?: number;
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
export function componentRuns(
  key: string,
  workflow: string,
  base: number,
  filters: { status: string; id: string; since?: number; source?: string },
) {
  return api<{ runs: Run[]; next: number | null; applied_source?: string }>({
    action: "runs",
    key,
    id: workflow,
    base,
    config: filters,
  });
}
export function inspectRun(id: string) {
  return api<Trace>({ action: "trace", id });
}
export function runEvents(id: string, base: number) {
  return api<Trace["events"]>({ action: "run-events", id, base });
}

export type RunSearch = {
  related_to?: string;
  query: string;
  conversation: string;
  status: string;
  source: string;
  hours: number;
  order: string;
  offset: number;
  limit: number;
};
export function searchRuns({ hours, ...filters }: RunSearch) {
  return api<{ runs: Run[]; total: number; diagnostics_partial?: boolean }>({
    action: "search-runs",
    config: {
      ...filters,
      ...(hours ? { since: Date.now() - hours * 3600000 } : {}),
    },
  });
}

export type RunStats = {
  count: number;
  succeeded: number;
  failed: number;
  cancelled: number;
  timed: number;
  p50: number | null;
  p95: number | null;
  p99: number | null;
};
export type Overview = {
  start: number;
  end: number;
  untimed: number;
  stats: RunStats;
  buckets: RunStats[];
  recent: Run[];
  failures: Run[];
  metrics: import("./metrics").HarnessMetrics;
  diagnostics_partial: boolean;
};
export function overview(hours: number, latest: boolean) {
  return api<Overview>({
    action: "search-runs",
    config: { dashboard: { hours, latest } },
  });
}
