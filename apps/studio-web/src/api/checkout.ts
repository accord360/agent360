export type RouteSpan = {
  line: number;
  trigger: string;
  destination: string;
  workflow: string;
  choices: Record<string, string>;
};
export type Checkout = {
  pairs?: Record<string, RouteSpan>;
  repository: string;
  directory: string;
  branch: string | null;
  target: string;
  commit: string;
  identity: string;
  changes: {
    path: string;
    state: "staged" | "unstaged" | "untracked";
    kind: string;
  }[];
  paths: Record<string, string[]>;
  writable: boolean;
  createRust?: boolean;
  settingsGranted?: boolean;
  sourceCurrent?: boolean;
  agentSettings?: Record<
    string,
    {
      values: {
        name: string;
        max_model_calls?: number;
        [field: string]: unknown;
      };
      model: string;
      limits: { minimum: number; maximum: number } | null;
    }
  >;
  writers?: Record<string, Descriptor["writer"]>;
  blocked?: Record<string, string>;
};
export type SourceFile = {
  id: string;
  path: string;
  owners: string[];
  text: string | null;
};
export type Patch = { id: string; next: string | null };
export type Proposal = {
  operation?: TriggerPlan;
  revision: string;
  base: string;
  edits: Patch[];
};
export type Comparison = SourceFile & Patch & { kind: string };
export type LocalResult = {
  context: Checkout;
  base: string;
  files: SourceFile[];
  draft?: Proposal;
  ticket?: string;
  diff?: Comparison[];
};

export type Descriptor = {
  memory_access?: {
    memory: string;
    origin: "AgentMemory";
    allowed_by_policy: string[];
    authority_available: boolean;
    requires_verified_thread: true;
    permission_checked_per_call: true;
  };
  version: number;
  pair?: RouteSpan;
  writer:
    "route-pair" | "rust" | "json" | "settings" | "trigger" | "markdown" | null;
  read_only: string | null;
  files: { path: string; owners: string[]; digest: string }[];
  dependencies: string[];
  schema: Record<string, any> | null;
  registered: boolean;
  section?: import("./project-components").ProjectSection;
};
export type Sources = {
  replacements?: Record<string, string>;
  version: 2;
  project: string;
  index_digest: string;
  entries: Record<string, Descriptor>;
};
export type TriggerPlan = {
  action: "create" | "rename" | "retire" | "update";
  id: string;
  nextId?: string;
  kind?: "webhook" | "cron";
  expression?: string;
  workflow?: string;
};
