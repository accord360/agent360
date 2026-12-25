import { projectKinds, type ProjectKind } from "./api/project-components";

export const sections = [
  "/agents",
  "/workflows",
  "/triggers",
  "/triggered-workflows",
  "/steps",
  "/tools",
] as const;
export type StudioSearch = {
  kind?: ProjectKind;
  component?: string;
  q?: string;
  step?: string;
  tab?: string;
  view?: "events" | "operations";
};
export function studioSearch(input: Record<string, unknown>): StudioSearch {
  const out: StudioSearch = {};
  const kind = projectKinds.find((k) => k === input.kind);
  if (kind) out.kind = kind;
  for (const key of ["component", "q", "step", "tab"] as const) {
    const value = input[key];
    if (typeof value === "string" && value) out[key] = value;
  }
  if (input.view === "events" || input.view === "operations")
    out.view = input.view;
  return out;
}
