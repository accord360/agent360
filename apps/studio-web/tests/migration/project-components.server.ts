import type { App, Item } from "../../src/api/index";
import { readManifest } from "./project-bindings.server";
import { projectKinds, type ProjectEntry } from "../../src/api/project-components";
import { title } from "../../src/triggeredWorkflows";

import { stepIdentity } from "../../src/stepLibrary";

function projectTitle(item: Item) {
  const name = item.name?.trim();
  return name && name !== item.id ? name : title(item.id);
}

function pair(id: string): [string, string] | undefined {
  try {
    const parts: unknown = JSON.parse(id);
    if (
      Array.isArray(parts) &&
      parts.length === 2 &&
      parts.every((p) => typeof p === "string" && p.length)
    )
      return [parts[0], parts[1]];
  } catch {}
}

// Bindings are metadata. The harness decides which components and relationships are visible.
export function projectComponents(
  app: App,
  items: Item[],
  local: boolean,
  fullCatalog: boolean,
  target?: import("./workspace.server").ProjectTarget,
): ProjectEntry[] | undefined {
  const root = target
    ? process.env.AGENT360_WORKSPACE_ROOT
    : process.env.AGENT360_COMPONENT_ROOT || process.env.AGENT360_SOURCE_ROOT;
  if (
    !local ||
    !root ||
    app.workspace.tenant !== "local" ||
    app.workspace.environment !== "development"
  )
    return;
  if (target) {
    if (
      !fullCatalog ||
      app.workspace.project !== target.id ||
      app.application !== target.application ||
      !app.sources
    )
      return;
  } else if (
    !["default", process.env.AGENT360_SOURCE_PROJECT].includes(
      app.workspace.project,
    ) ||
    (process.env.AGENT360_SOURCE_PROJECT &&
      app.application !== process.env.AGENT360_SOURCE_PROJECT)
  )
    return;
  // The authenticated build supplies the complete catalog. Only legacy discovery reads the map.
  const visible = new Map(items.map((item) => [item.key, item]));
  if (
    fullCatalog &&
    app.sources?.version === 2 &&
    app.sources.project === app.application
  ) {
    const entries = app.sources.entries;
    const list = new Map<string, ProjectEntry>();
    for (const [key, d] of Object.entries(entries)) {
      const item = visible.get(key);
      const kind = key.split("/")[0],
        id = key.slice(kind.length + 1);
      const step = kind === "step" ? pair(id) : undefined;
      const identity = step && item ? stepIdentity(item) : key;
      const name = step
        ? title(item?.definition || step[1])
        : item
          ? projectTitle(item)
          : title(id);
      const entry: ProjectEntry = list.get(identity) ?? {
        kind,
        key,
        name,
        version: step ? item?.version : undefined,
        files: [],
        owners: [],
        usages: [],
        references: [],
        reason: d.read_only ?? undefined,
        source: true,
        section: d.section,
      };
      for (const file of d.files) {
        const path = file.path.replace(/^src\/agent360_src\//, "");
        if (!entry.files.includes(path)) entry.files.push(path);
      }
      if (step) entry.usages.push({ key, name: title(step[0]) });
      if (kind === "surface")
        for (const [k, b] of Object.entries(entries)) {
          if (!k.startsWith("binding/") || !b.dependencies.includes(key))
            continue;
          for (const a of b.dependencies.filter((x) => x.startsWith("agent/")))
            entry.owners.push({ key: a, name: title(a.slice(6)) });
        }
      entry.references = [
        ...new Set([
          ...entry.references!,
          ...d.dependencies,
          ...Object.keys(entries).filter((k) =>
            entries[k].dependencies.includes(key),
          ),
        ]),
      ].filter(
        (k) => k !== "configuration/defaults" && Object.hasOwn(entries, k),
      );
      list.set(identity, entry);
    }
    return [...list.values()].sort((a, b) => a.name.localeCompare(b.name));
  }
  let manifest;
  try {
    manifest = readManifest(root, app.application);
  } catch {
    return;
  }
  const groups = new Map<string, ProjectEntry>();
  const owners = new Map<string, ProjectEntry["owners"]>();
  for (const binding of items) {
    if (binding.kind !== "binding") continue;
    const ids = pair(binding.id);
    if (!ids) continue;
    const agent = visible.get("agent/" + ids[0]);
    if (!agent) continue;
    const list = owners.get(ids[1]) ?? [];
    list.push({ key: agent.key, name: projectTitle(agent) });
    owners.set(ids[1], list);
  }
  for (const item of items) {
    const kind = projectKinds.find((k) => k === item.kind);
    if (!kind || item.key !== kind + "/" + item.id) continue;
    const files = manifest
      .get(item.key)
      ?.filter(
        (path) =>
          path.startsWith("src/agent360_src/" + kind + "s/") ||
          (kind === "surface" &&
            path.startsWith("src/agent360_src/channels/")) ||
          (kind === "step" && path.startsWith("src/agent360_src/workflows/")),
      )
      .filter((path) => path.endsWith(".rs") && !path.includes("/prompts/"));
    if (!files?.length) continue;
    const step = kind === "step" ? pair(item.id) : undefined;
    if (kind === "step" && !step) continue;
    const identity = step ? stepIdentity(item) : item.key;
    let entry = groups.get(identity);
    if (!entry) {
      entry = {
        kind,
        key: item.key,
        name: step ? title(item.definition || step[1]) : projectTitle(item),
        version: step && item.definition ? item.version : undefined,
        files: [],
        owners: kind === "surface" ? (owners.get(item.id) ?? []) : [],
        usages: [],
      };
      groups.set(identity, entry);
    }
    if (fullCatalog)
      for (const file of files) {
        const relative = file.slice("src/agent360_src/".length);
        if (!entry.files.includes(relative)) entry.files.push(relative);
      }
    if (step) entry.usages.push({ key: item.key, name: title(step[0]) });
  }
  return [...groups.values()].sort((a, b) => a.name.localeCompare(b.name));
}
