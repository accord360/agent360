import { type ProjectKind } from "./api/project-components";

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
  section?: import("./api/project-components").ProjectSection;
  component?: string;
  q?: string;
  step?: string;
  tab?: string;
  view?: "events" | "operations";
};
export function studioSearch(input: Record<string, unknown>): StudioSearch {
  const out: StudioSearch = {};
  if (
    input.section === "settings" ||
    input.section === "system" ||
    input.section === "components"
  )
    out.section = input.section;
  if (typeof input.kind === "string" && /^[a-z][a-z-]{0,63}$/.test(input.kind))
    out.kind = input.kind;
  for (const key of ["component", "q", "step", "tab"] as const) {
    const value = input[key];
    if (typeof value === "string" && value) out[key] = value;
  }
  if (input.view === "events" || input.view === "operations")
    out.view = input.view;
  return out;
}
