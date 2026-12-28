import type { App, Item } from "./index";

import { type ProjectEntry } from "./project-components";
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

function sourceEntries(app: App, items: Item[], fullCatalog: boolean) {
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
}
import { triggeredWorkflows } from "../triggeredWorkflows";
import type { Detail, Rights } from "./index";

// Project only metadata the authenticated harness has already authorized.
export async function presentCatalog(
  data: { app: App; rights: Rights; items: Item[]; builtins: Item[] },
  read: (item: Item) => Promise<Detail>,
) {
  const { app, rights, items, builtins } = data;
  if (!items) return data;
  for (const i of items)
    if (i.kind === "trigger") {
      i.name = title(i.id);
      i.caption =
        i.triggerKind === "message"
          ? "Built-in · User message"
          : i.triggerKind === "cron"
            ? "Scheduled · UTC"
            : "Webhook";
      if (i.path === "/v1/webhooks/{trigger}") {
        i.path = i.path.replace("{trigger}", encodeURIComponent(i.id));
        i.url = app.server + i.path;
      }
    }
  const routes = await triggeredWorkflows(items, app.generation, read);
  return {
    app,
    rights,
    project: sourceEntries(app, items, rights.full_catalog === true),
    prompts: items.filter((i) => i.kind === "prompt").map((i) => i.key),
    components: items
      .filter(
        (i) =>
          !["binding", "surface-option", "prompt", "surface", "route"].includes(
            i.kind,
          ),
      )
      .concat(routes, builtins),
  };
}
