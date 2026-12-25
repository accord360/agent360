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
};
export type SourceFile = {
  id: string;
  path: string;
  owners: string[];
  text: string | null;
};
export type Patch = { id: string; next: string | null };
export type Proposal = {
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
