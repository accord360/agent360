import { presentCatalog } from "./catalog";
export type Builtin = {
  category?: string;
  schema?: Record<string, unknown>;
  available: boolean;
  id: string;
  name: string;
  version: string;
  audience: string;
  input: string;
  output: string;
  modes: string[];
  reason?: string;
};
export type Item = {
  origin?: string;
  builtin?: Builtin;
  destination?: string;
  triggerKind?: string;
  path?: string;
  auth?: string;
  url?: string;
  references?: string[];
  trigger?: string;
  definition?: string;
  version?: string;
  caption?: string;
  internal?: boolean;
  name?: string;
  kind: string;
  id: string;
  key: string;
};
export type Config = Record<string, unknown>;
export type Component = {
  kind: string;
  id: string;
  config: Config;
  references: string[];
  schema: {
    readOnly?: boolean;
    properties?: Record<string, { type: string; maximum?: number }>;
  };
};
export type Version = {
  revision: number;
  origin: string;
  descriptor: Component;
};
type ReviewedValue = {
  commit?: string;
  config?: Config;
  revision?: string;
  removed?: boolean;
  unavailable?: boolean;
  fields?: Record<string, { owner: string; origin: string }>;
  effective_limit?: number;
};
export type Profiles = {
  eligible: {
    key: string;
    label: string;
    model: string;
    value: string;
    revision: string;
    calls: number;
    max_output_tokens?: number | null;
    thinking?: unknown;
    temperature?: number | null;
    top_p?: number | null;
    reasoning_effort?: string | null;
    evidence: "ordinary" | "offline" | "live";
  }[];
  excluded: { key: string; reason: string }[];
};
export type Detail = {
  profiles?: Profiles | null;
  reviewed?: {
    status: "verified" | "local" | "read-only";
    drift?: boolean;
    effective_limit?: number | null;
    candidate?: ReviewedValue | null;
    active?: ReviewedValue;
  } | null;
  tool_description?: string | null;
  tool_output_schema?: unknown;
  step_schema?: Component | null;
  model?: string | null;
  choices?: string[];
  testable?: boolean;
  test_input?: unknown;
  graph?: import("../components/workflows/WorkflowView").Topology | null;
  destinations?: Array<{
    key: string;
    name: string;
    attached: boolean;
    enabled: boolean;
  }>;
  source_default?: Config | null;
  default?: Config;
  generation: number;
  component: Component;
};
export type App = {
  serving?: import("./runs").ReleasePin | null;
  storage?: { durable: boolean; ready_tables: string[] } | null;
  sources?: import("./checkout").Sources;
  build?: string | null;
  server?: string;
  application: string;
  release: string;
  generation: number;
  workspace: { environment: string; tenant: string; project: string };
};
export type Rights = {
  agent_tests?: boolean;
  live_confirmation?: boolean;
  reviewed_deployment?: boolean;
  linked?: boolean;
  source_author?: boolean;
  full_catalog?: boolean;
  managed?: boolean;
  checkoutExpires?: number;
  checkout?: import("./checkout").Checkout;
  viewer?: string;
  traces: boolean;
  execute: boolean;
  read: boolean;
  edit: boolean;
  preview: boolean;
  publish: boolean;
  source_sync: boolean;
};
export type Command = {
  action:
    | "git-open"
    | "git-save"
    | "git-review"
    | "git-apply"
    | "git-discard"
    | "git-status"
    | "connections"
    | "definitions"
    | "services"
    | "service-preview"
    | "managed"
    | "source-files"
    | "source-review"
    | "source-save"
    | "sync-preview"
    | "sync-apply"
    | "test-component"
    | "test-step"
    | "schedule-list"
    | "schedule-status"
    | "schedule-history"
    | "run-exchange"
    | "run-events"
    | "trace"
    | "harness-metrics"
    | "runs"
    | "search-runs"
    | "message-preview"
    | "message-action"
    | "agent-tests"
    | "test-stream"
    | "playground"
    | "connect"
    | "disconnect"
    | "catalog"
    | "detail"
    | "agent-surface"
    | "save"
    | "release-plan"
    | "release-activate"
    | "publish"
    | "preview"
    | "agent-history"
    | "restore-agent"
    | "history"
    | "validate";
  ticket?: string;
  token?: string;
  key?: string;
  id?: string;
  base?: number;
  source?: number;
  config?: Config;
};

function send(cmd: Command, signal?: AbortSignal) {
  const { action, ...body } = cmd;
  return fetch("/api/studio/v1/" + action, {
    method: "POST",
    credentials: "same-origin",
    redirect: "error",
    cache: "no-store",
    signal,
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
}
export async function api<T>(cmd: Command): Promise<T> {
  const response = await send(cmd);
  const data = await response.json();
  if (!response.ok) throw Error(data.error || "Studio is unavailable");
  if (cmd.action === "catalog")
    return (await presentCatalog(data, (i) =>
      api<Detail>({ action: "detail", key: i.key }),
    )) as T;
  return data as T;
}
export function watchTest({
  data,
  signal,
}: {
  data: Config;
  signal?: AbortSignal;
}) {
  return send({ action: "test-stream", config: data }, signal);
}
