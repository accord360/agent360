// Loaded only by the development server. The client never supplies a workspace.
import { createHash, randomUUID } from "node:crypto";
import {
  lstatSync,
  realpathSync,
  readFileSync,
  renameSync,
  unlinkSync,
  openSync,
  closeSync,
  fsyncSync,
  writeFileSync,
} from "node:fs";
import { dirname, resolve } from "node:path";
import { isDeepStrictEqual } from "node:util";
import {
  loadProjectBindings,
  type ProjectBindings,
} from "./project-bindings.server";
import type { Command, App, Detail, Version } from "../../src/api/index";

type Edit = { path: string; file: string; text: string; next: string };
const tickets = new Map<
  string,
  { hash: string; session: string; until: number }
>();
function reject(status = 403): never {
  throw new Response(null, { status });
}
function project(token: string, url: URL, app: App) {
  const origin = new URL(process.env.STUDIO_ORIGIN || "http://127.0.0.1:3612");
  const root = process.env.AGENT360_SOURCE_ROOT;
  if (
    !root ||
    process.env.AGENT360_SOURCE_SYNC !== "1" ||
    token.length < 24 ||
    token !== process.env.AGENT360_DEVELOPER_TOKEN ||
    ![url, origin].every((u) => ["127.0.0.1", "[::1]"].includes(u.hostname)) ||
    app.workspace.tenant !== "local" ||
    app.workspace.project !==
      (process.env.AGENT360_SOURCE_PROJECT || "default") ||
    app.workspace.environment !== "development"
  )
    reject();
  try {
    return loadProjectBindings(root, app.application);
  } catch {
    reject();
  }
}
export function allowed(token: string, url: URL, app: App) {
  try {
    return !!project(token, url, app);
  } catch {
    return false;
  }
}
function safe(text: unknown): asserts text is string {
  if (
    typeof text !== "string" ||
    Buffer.byteLength(text) > 262144 ||
    text.includes("\0") ||
    text.includes("\ufffd") ||
    /-----BEGIN [^\n]*PRIVATE KEY-----|(?:password|secret|api[_-]?key|access[_-]?token|token)\b(?:["']|\s*:\s*&?str)?\s*[:=]\s*["'][^"'\n]+|(?:postgres(?:ql)?|https?):\/\/[^\s/]+:[^\s/]+@|\b(?:sk-[\w-]{20,}|AIza[\w-]{30,}|xox[baprs]-[\w-]+|gh[pousr]_[\w]{20,}|AKIA[A-Z0-9]{16})/i.test(
      text,
    )
  )
    reject();
}
function read(project: ProjectBindings, key: string, file: string) {
  const path = project.resolve(key, file);
  if (lstatSync(path).size > 262144) reject();
  const text = readFileSync(path, "utf8");
  safe(text);
  return { path, file, text };
}
export function apply({ path, text, next }: Edit, replace = renameSync) {
  if (text === next) return;
  safe(next);
  const tmp = resolve(dirname(path), ".studio-" + randomUUID());
  const current = () => {
    if (
      realpathSync(path) !== path ||
      lstatSync(path).nlink !== 1 ||
      readFileSync(path, "utf8") !== text
    )
      reject(409);
  };
  current();
  const fd = openSync(tmp, "wx", lstatSync(path).mode & 0o777);
  try {
    try {
      writeFileSync(fd, next);
      fsyncSync(fd);
    } finally {
      closeSync(fd);
    }
    current();
    replace(tmp, path);
  } catch (e) {
    unlinkSync(tmp);
    throw e;
  }
}
const defaults = "configuration/defaults";
function configuration(
  p: ProjectBindings,
  key: string,
  d: Detail,
  config: Detail["component"]["config"],
  fields: string[],
) {
  if (key.startsWith("prompt/")) {
    const file = p.files(key).find((f) => f.endsWith(".md"));
    if (
      !file ||
      typeof config.text !== "string" ||
      !config.text.trim() ||
      config.text.length > 32768
    )
      reject();
    const edit = read(p, key, file);
    const next = config.text.trimEnd() + "\n";
    if (
      edit.text !== String(d.default?.text).trimEnd() + "\n" &&
      edit.text !== next
    )
      reject(409);
    return { ...edit, next, before: edit.text, after: next };
  }
  const file = p.files(defaults)[0];
  if (
    !file?.endsWith(".json") ||
    !/^(agent|model|binding|agent-tool|surface-option|step-schema)\//.test(key)
  )
    reject();
  const edit = read(p, defaults, file);
  const values = JSON.parse(edit.text);
  if (
    !values ||
    Array.isArray(values) ||
    typeof values !== "object" ||
    JSON.stringify(values, null, 2) + "\n" !== edit.text
  )
    reject(409);
  const current = values[key] ?? null;
  const baseline = d.source_default ?? d.default;
  if (
    current === null &&
    (d.source_default != null || Object.hasOwn(values, key))
  )
    reject(409);
  const before = current ?? d.default;
  if (
    !baseline ||
    !before ||
    typeof before !== "object" ||
    Array.isArray(before)
  )
    reject(409);
  const merged = { ...before };
  for (const field of fields) {
    if (
      !isDeepStrictEqual(before[field], baseline[field]) &&
      !isDeepStrictEqual(before[field], config[field])
    )
      reject(409);
    merged[field] = config[field];
  }
  const match = isDeepStrictEqual(before, merged);
  const next = match
    ? edit.text
    : JSON.stringify({ ...values, [key]: merged }, null, 2) + "\n";
  return {
    ...edit,
    next,
    before: JSON.stringify(before, null, 2),
    after: JSON.stringify(merged, null, 2),
  };
}
export async function sync(
  input: Command,
  session: string,
  token: string,
  url: URL,
  call: (path: string, body?: unknown) => Promise<any>,
) {
  const app: App = await call("application"),
    p = project(token, url, app);
  const key = input.key;
  const rights = await call("capabilities");
  if (!session || !rights.edit || !rights.full_catalog || !key) reject();
  const split = key.indexOf("/"),
    kind = key.slice(0, split),
    id = key.slice(split + 1);
  if (split < 1 || !/^[-a-z]+$/.test(kind) || !id || id === "." || id === "..")
    reject();
  const detail: Detail = await call(
    "components/" + kind + "/" + encodeURIComponent(id),
  );
  if (detail.generation !== input.base || app.generation !== input.base)
    reject(409);
  const code = input.action.startsWith("source-");
  let edit: Edit, before: string, after: string;
  let selection: { fields: string[]; baseline: string } | undefined;
  if (code) {
    const files = p.files(key).filter((f) => /\.(rs|md)$/.test(f));
    if (input.action === "source-files")
      return {
        files: files.map((path) => ({
          path,
          content: read(p, key, path).text,
        })),
      };
    const { path, original, next } = input.config ?? {};
    if (typeof path !== "string" || !files.includes(path)) reject();
    safe(next);
    const current = read(p, key, path);
    if (current.text !== original) reject(409);
    edit = { ...current, next };
    before = current.text;
    after = next;
  } else {
    let config = detail.component.config;
    if (input.id) {
      if (!/^[a-f0-9]{32}$/.test(input.id)) reject();
      const draft = await call("drafts/" + input.id + "/preview", {});
      if (draft.key !== key || draft.base !== input.base) reject(409);
      config = draft.after;
    }
    const revision = input.config?.revision;
    if (revision !== undefined) {
      if (input.id || !Number.isSafeInteger(revision)) reject();
      const history: { versions: Version[] } = await call(
        "components/" + kind + "/" + encodeURIComponent(id) + "/versions",
      );
      const version = history.versions.find((v) => v.revision === revision);
      if (
        !version ||
        version.descriptor.kind !== kind ||
        version.descriptor.id !== id
      )
        reject(409);
      config = version.descriptor.config;
    }
    const fields = Object.keys(config).filter(
      (field) =>
        Object.hasOwn(detail.component.config, field) &&
        !["__proto__", "prototype", "constructor"].includes(field) &&
        (kind !== "prompt" || field === "text"),
    );
    const selected = input.config?.fields ?? fields;
    if (
      !Array.isArray(selected) ||
      !selected.length ||
      selected.some((f) => !fields.includes(f))
    )
      reject();
    const baseline = JSON.stringify(
      detail.source_default ?? detail.default ?? {},
      null,
      2,
    );
    safe(baseline);
    selection = { fields, baseline };
    const plan = configuration(p, key, detail, config, selected);
    edit = plan;
    before = plan.before;
    after = plan.after;
  }
  safe(edit.next);
  const hash = createHash("sha256")
    .update(
      JSON.stringify([
        code,
        key,
        app,
        edit,
        input.id,
        input.config,
        token,
        url.origin,
      ]),
    )
    .digest("hex");
  const now = Date.now();
  for (const [id, t] of tickets) if (t.until < now) tickets.delete(id);
  if (input.action === "sync-preview" || input.action === "source-review") {
    const ticket = randomUUID();
    tickets.set(ticket, { session, hash, until: now + 60000 });
    return { ticket, file: edit.file, before, after, ...selection };
  }
  if (input.action !== "sync-apply" && input.action !== "source-save") reject();
  const ticket = tickets.get(input.ticket ?? "");
  tickets.delete(input.ticket ?? "");
  if (!ticket || ticket.session !== session || ticket.hash !== hash)
    reject(409);
  apply(edit);
  return { saved: true };
}
