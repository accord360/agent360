import type { App, Item } from "./index";
import { readManifest } from "./project-bindings.server";
import { projectKinds, type ProjectEntry } from "./project-components";
import { title } from "../triggeredWorkflows";

import { stepIdentity } from "../stepLibrary";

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
): ProjectEntry[] | undefined {
  const root =
    process.env.AGENT360_COMPONENT_ROOT || process.env.AGENT360_SOURCE_ROOT;
  if (
    !local ||
    !root ||
    app.workspace.tenant !== "local" ||
    app.workspace.environment !== "development" ||
    !["default", process.env.AGENT360_SOURCE_PROJECT].includes(
      app.workspace.project,
    )
  )
    return;
  let manifest;
  try {
    manifest = readManifest(root, app.application);
  } catch {
    return;
  }
  const visible = new Map(items.map((item) => [item.key, item]));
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
