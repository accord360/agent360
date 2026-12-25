export const projectKinds = [
  "agent",
  "workflow",
  "step",
  "tool",
  "surface",
] as const;
export type ProjectKind = (typeof projectKinds)[number];
export type ProjectEntry = {
  kind: ProjectKind;
  key: string;
  name: string;
  version?: string;
  files: string[];
  owners: { key: string; name: string }[];
  usages: { key: string; name: string }[];
};
export const groupNames: Record<ProjectKind, string> = {
  agent: "Agents",
  workflow: "Workflows",
  step: "Steps",
  tool: "Tools",
  surface: "Surfaces",
};

export function groupProject(entries: ProjectEntry[], search: string) {
  const query = search.trim().toLowerCase();
  return projectKinds.map((kind) => ({
    kind,
    title: groupNames[kind],
    entries: entries.filter(
      (item) =>
        item.kind === kind &&
        (!query ||
          [
            item.name,
            item.key,
            ...item.files,
            ...item.owners.map((o) => o.name),
            ...item.usages.map((o) => o.name),
          ].some((part) => part.toLowerCase().includes(query))),
    ),
  }));
}
