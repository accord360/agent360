export const sections = [
  "/agents",
  "/workflows",
  "/triggers",
  "/triggered-workflows",
  "/steps",
  "/tools",
] as const;
export type StudioSearch = {
  component?: string;
  q?: string;
  step?: string;
  tab?: string;
  view?: "events" | "operations";
};
export function studioSearch(input: Record<string, unknown>): StudioSearch {
  const out: StudioSearch = {};
  for (const key of ["component", "q", "step", "tab"] as const) {
    const value = input[key];
    if (typeof value === "string" && value) out[key] = value;
  }
  if (input.view === "events" || input.view === "operations")
    out.view = input.view;
  return out;
}
