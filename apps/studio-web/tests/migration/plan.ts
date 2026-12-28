import { isDeepStrictEqual as same } from "node:util";
import { check, safe } from "./checkout.ts";
import type {
  Sources,
  SourceFile,
  Patch,
  TriggerPlan,
  RouteSpan,
} from "../../src/api/checkout.ts";

function record(value: unknown): asserts value is Record<string, any> {
  check(!!value && typeof value === "object" && !Array.isArray(value), 422);
}
function fields(schema: any, data: unknown) {
  record(data);
  const props = schema?.properties;
  check(
    props && same(Object.keys(data).sort(), Object.keys(props).sort()),
    422,
  );
  for (const [k, v] of Object.entries(data)) {
    const r = props[k];
    switch (r.type) {
      case "integer":
        check(Number.isSafeInteger(v) && v >= r.minimum && v <= r.maximum, 422);
        break;
      case "boolean":
        check(typeof v === "boolean", 422);
        break;
      case "string":
        check(
          typeof v === "string" &&
            v.trim() &&
            Buffer.byteLength(v) <= (r.maxLength ?? 32768) &&
            (!r.enum || r.enum.includes(v)),
          422,
        );
        break;
      case "json-schema":
        if (v !== null) record(v);
        break;
      default:
        check(false, 422);
    }
  }
}
export function belongs(key: string, agent: string) {
  if (key === "agent/" + agent || key === "model/" + agent) return true;
  const [kind, id] = key.split("/");
  return (
    ["binding", "agent-tool", "surface-option"].includes(kind) &&
    JSON.parse(id)[0] === agent
  );
}
export function validateSource(
  s: Sources,
  key: string,
  files: SourceFile[],
  edits: Patch[],
  pair?: RouteSpan,
) {
  const restoring = key.startsWith("restore/");
  const entry = s.entries[key],
    defaults = s.entries["configuration/defaults"];
  check(restoring || (entry?.writer && !entry.read_only));
  for (const edit of edits) {
    const f = files.find((x) => x.id === edit.id);
    check(f && f.text !== null && edit.next !== null);
    if (f.path.endsWith(".md")) {
      check(restoring || entry.writer === "markdown");
      continue;
    }
    if (entry?.writer === "route-pair") {
      check(
        pair &&
          edits.length === 1 &&
          files.length === 1 &&
          f.owners.includes(key) &&
          f.path.endsWith("src/agent360_src/project.rs"),
      );
      const lines = f.text.split("\n"),
        i = pair.line - 1;
      const current = lines[i];
      check(
        current?.trim() ===
          "triggered_workflow(" +
            pair.trigger +
            " => " +
            pair.destination +
            ");",
        409,
      );
      check(
        Object.values(pair.choices).some((symbol) => {
          if (!/^[A-Za-z_][A-Za-z_0-9]*$/.test(symbol)) return false;
          lines[i] = current.replace(
            "=> " + pair.destination + ");",
            "=> " + symbol + ");",
          );
          return lines.join("\n") === edit.next;
        }),
        422,
      );
      continue;
    }
    if (entry?.writer === "rust") {
      check(f.path.endsWith(".rs") && edit.next.trim());
      continue;
    }
    const value = JSON.parse(edit.next);
    record(value);
    if (entry?.writer === "json") {
      if (entry.schema?.properties) fields(entry.schema, value);
      continue;
    }
    check(
      (restoring || entry?.writer === "settings") &&
        f.owners.includes("configuration/defaults"),
    );
    const old = JSON.parse(f.text);
    const rules = defaults.schema?.properties;
    for (const k of new Set([...Object.keys(old), ...Object.keys(value)])) {
      if (same(value[k], old[k])) continue;
      check(
        Object.hasOwn(rules, k) &&
          f.owners.includes(k) &&
          Object.hasOwn(value, k),
      );
      check(
        restoring
          ? belongs(k, key.slice(8))
          : key === "configuration/defaults" || k === key,
      );
      fields(rules[k].schema, value[k]);
    }
  }
}
const path = (id: string) => "src/agent360_src/triggers/" + id + ".json";
const route = (id: string) => "route/" + JSON.stringify([id, null]);
const valid = (id: unknown): id is string =>
  typeof id === "string" && /^[a-z][a-z0-9-]{0,62}$/.test(id);
export function triggerPlan(
  s: Sources,
  files: SourceFile[],
  op: TriggerPlan,
  allocate: (id: string) => SourceFile,
) {
  record(op);
  check(
    Object.keys(op).every(
      (k) =>
        ["action", "id", "nextId", "kind", "expression", "workflow"].includes(
          k,
        ) && typeof (op as Record<string, unknown>)[k] === "string",
    ),
  );
  safe(JSON.stringify(op));
  const { action, id, kind, workflow, expression } = op;
  check(valid(id) && ["create", "update", "rename", "retire"].includes(action));
  const owned = (key: string) => {
    const file = files.find((f) => f.owners.includes(key));
    check(file && file.text !== null, 409);
    return file;
  };
  const map = owned("registration/triggers"),
    routes = owned("registration/routes");
  const mapping = JSON.parse(map.text!);
  check(same(Object.keys(mapping).sort(), ["retired", "sources"]), 409);
  const { sources, retired } = mapping,
    targets = JSON.parse(routes.text!);
  check(
    Array.isArray(retired) &&
      same(Object.keys(sources).sort(), Object.keys(targets).sort()),
    409,
  );
  const entries = s.entries;
  const active = Object.keys(entries)
    .filter((k) => k.startsWith("trigger/") && entries[k].writer === "trigger")
    .map((k) => k.slice(8));
  check(same(active.sort(), Object.keys(sources).sort()), 409);
  for (const t of active) {
    check(
      valid(t) &&
        !retired.includes(t) &&
        sources[t] === path(t) &&
        (owned("trigger/" + t).path === path(t) ||
          owned("trigger/" + t).path.endsWith("/" + path(t))),
      409,
    );
    check(
      entries[route(t)]?.writer === "trigger" &&
        entries["workflow/" + targets[t]]?.registered,
      409,
    );
  }
  const edits: Patch[] = [];
  function write(f: SourceFile, v: unknown) {
    if (v !== null && f.text !== null && same(JSON.parse(f.text), v)) return;
    edits.push({
      id: f.id,
      next: v === null ? null : JSON.stringify(v, null, 2) + "\n",
    });
  }
  const next = action === "rename" ? op.nextId : id;
  if (action !== "create") check(active.includes(id), 409);
  if (action === "rename" || action === "retire") {
    const key = "trigger/" + id;
    check(
      !Object.entries(entries).some(
        ([k, d]) =>
          k !== route(id) &&
          (d.dependencies.includes(key) || d.dependencies.includes(route(id))),
      ),
    );
    check(owned(key).owners.length === 1);
    // A rename/retirement invalidates any references that were added
    // since the build. Only act against the declared trigger definition.
    const live = owned(key);
    check(
      live.text !== null &&
        same(
          Object.keys(JSON.parse(live.text)).sort(),
          JSON.parse(live.text).kind === "webhook"
            ? ["kind"]
            : ["expression", "kind"],
        ),
      409,
    );
    if (action === "rename") {
      check(valid(next));
      targets[next] = targets[id];
    }
    delete sources[id];
    delete targets[id];
    retired.push(id);
    write(owned(key), null);
  }
  if (action === "create" || action === "rename") {
    check(
      valid(next) &&
        !retired.includes(next) &&
        !entries["trigger/" + next] &&
        !entries[route(next)] &&
        !Object.hasOwn(sources, next),
      409,
    );
    sources[next] = path(next);
    const file = allocate(next);
    files.push(file);
    if (action === "rename")
      edits.push({ id: file.id, next: owned("trigger/" + id).text });
  }
  if (action === "create" || action === "update") {
    check(
      valid(workflow) &&
        entries["workflow/" + workflow]?.registered &&
        entries["workflow/" + workflow]?.files.length,
      422,
    );
    check(kind === "cron" || kind === "webhook", 422);
    if (kind === "cron") {
      check(typeof expression === "string" && expression.length <= 80, 422);
      const parts = expression.split(" ");
      check(
        parts.length === 6 &&
          parts.every(
            (x, i) =>
              x === "*" ||
              (/^\d{1,2}$/.test(x) &&
                +x >= (i < 3 ? 0 : 1) &&
                +x <= [59, 59, 23, 31, 12, 7][i]),
          ),
        422,
      );
    }
    targets[id] = workflow;
    const f = files.find((f) => f.owners.includes("trigger/" + id))!;
    write(f, kind === "cron" ? { kind, expression } : { kind });
  }
  write(map, { sources, retired });
  write(routes, targets);
  return edits;
}
