export type Checkout = {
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
  version: number;
  writer: "rust" | "json" | "settings" | "trigger" | "markdown" | null;
  read_only: string | null;
  files: { path: string; owners: string[]; digest: string }[];
  dependencies: string[];
  schema: Record<string, any> | null;
  registered: boolean;
  section?: import("./project-components").ProjectSection;
};
export type Sources = {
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
