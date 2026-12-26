export const projectKinds = [
  "agent",
  "workflow",
  "step",
  "tool",
  "surface",
] as const;
export type ProjectKind = string;
export type ProjectSection = "components" | "settings" | "system";
export type ProjectEntry = {
  section?: ProjectSection;
  kind: ProjectKind;
  key: string;
  name: string;
  version?: string;
  files: string[];
  reason?: string;
  references?: string[];
  source?: boolean;
  owners: { key: string; name: string }[];
  usages: { key: string; name: string }[];
};
export const groupNames: Record<ProjectKind, string> = {
  agent: "Agents",
  workflow: "Workflows",
  step: "Steps",
  tool: "Tools",
  surface: "Channels",
  storage: "Application storage",
  observability: "Observability",
  "mcp-server": "MCP Servers",
  "memory-policy": "Agent memory",
  "model-choice": "Model profiles",
  table: "Data tables",
  workspace: "Workspaces",
  sandbox: "Sandbox",
};

export function groupProject(
  entries: ProjectEntry[],
  search: string,
  section: ProjectSection = "components",
) {
  entries = entries.filter(
    (item) => (item.section ?? "components") === section,
  );
  const query = search.trim().toLowerCase();
  return [
    ...new Set<string>([
      ...(section === "components" ? projectKinds : []),
      ...entries.map((i) => i.kind).sort(),
    ]),
  ].map((kind) => ({
    kind,
    title: Object.hasOwn(groupNames, kind)
      ? groupNames[kind]
      : kind.replaceAll("-", " ").replace(/^./, (c) => c.toUpperCase()),
    entries: entries.filter(
      (item) =>
        item.kind === kind &&
        (!query ||
          [
            item.name,
            item.key,
            ...item.files,
            ...(item.references ?? []),
            ...item.owners.map((o) => o.name),
            ...item.usages.map((o) => o.name),
          ].some((part) => part.toLowerCase().includes(query))),
    ),
  }));
}
