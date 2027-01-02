import { type ProjectKind } from "./api/project-components";

export const sections = [
  "/agents",
  "/workflows",
  "/triggers",
  "/triggered-workflows",
  "/steps",
  "/tools",
] as const;
export const runViews = {
  timeline: "Timeline",
  traces: "Traces",
  logs: "Logs",
  metrics: "Metrics",
  execution: "Execution",
  events: "Events",
} as const;
export function runViewKey(view: unknown): keyof typeof runViews {
  if (view === "operations") return "metrics";
  if (view === "waterfall") return "traces";
  return typeof view === "string" && Object.hasOwn(runViews, view)
    ? (view as keyof typeof runViews)
    : "timeline";
}

export type StudioSearch = {
  kind?: ProjectKind;
  section?: import("./api/project-components").ProjectSection;
  component?: string;
  q?: string;
  thread?: string;
  turn?: string;
  side?: string;
  step?: string;
  tab?: string;
  review?: "files" | "tools" | "surfaces" | "versions";
  span?: string;
  view?: keyof typeof runViews | "operations";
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
  for (const key of [
    "component",
    "q",
    "step",
    "tab",
    "thread",
    "turn",
    "side",
  ] as const) {
    const value = input[key];
    if (typeof value === "string" && value) out[key] = value;
  }
  if (out.component?.startsWith("agent/")) {
    if (out.tab === "source") delete out.tab;
    else if (!out.tab && (input.review === "files" || input.review === "tools" ||
      input.review === "surfaces" || input.review === "versions"))
      out.review = input.review;
  }
  if (out.tab === "chat" && out.component?.startsWith("agent/")) {
    out.tab = "playground";
    delete out.thread;
    delete out.turn;
    delete out.side;
  }
  if (out.tab === "test" && /^(agent|workflow|route)\//.test(out.component ?? ""))
    out.tab = "tests";
  if (input.view === "operations") out.view = "operations";
  else if (runViewKey(input.view) !== "timeline") out.view = runViewKey(input.view);
  if ((out.view === "traces" || out.view === "logs") && typeof input.span==="string" && /^[a-f0-9]{16}$/.test(input.span)) out.span=input.span;
  return out;
}

export function detailTabs(
  kind: string,
  options: { instructions?: boolean; playground?: boolean; source?: boolean } = {},
) {
  const tabs = ["Settings"];
  if (kind === "trigger") return tabs;
  if (kind === "route" || kind === "workflow") tabs.push("Graph", "Access");

  if (kind === "agent") {
    if (options.instructions) tabs.push("Instructions");
    tabs.push("Tools", "Surfaces");
    if (options.playground) tabs.push("Playground");
  }
  if (["agent", "workflow", "route"].includes(kind)) tabs.push("Runs", "Tests");
  else tabs.push("Test");
  if (kind === "route") return tabs;
  tabs.push("Versions", "References");
  if (kind !== "agent" && options.source) tabs.push("Source");
  return tabs;
}

// The first view in each library is its sidebar destination. Keep sections
// in catalog group order so direct links still resolve to their own records.
export const workflowViews = [
  { path: "/triggered-workflows", title: "Triggered Workflows" },
  { path: "/workflows", title: "Definitions" },
  { path: "/steps", title: "Steps" },
  { path: "/triggers", title: "Triggers" },
] as const;

export const libraries = [
  {
    label: "Agent library",
    views: [
      { path: "/agents", title: "Agents" },
      { path: "/tools", title: "Tools" },
    ],
  },
  { label: "Workflow library", views: workflowViews },
] as const;
