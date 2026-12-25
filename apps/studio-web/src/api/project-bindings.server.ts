import { lstatSync, realpathSync, readFileSync } from "node:fs";
import { isAbsolute, resolve } from "node:path";

export interface ProjectBindings {
  readonly project: string;
  files(key: string): readonly string[];
  resolve(key: string, relative: string): string;
}
function check(ok: unknown): asserts ok {
  if (!ok) throw new Error("Studio project binding denied");
}
function record(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value);
}
function regular(root: string, relative: string) {
  const path = resolve(root, relative);
  const stat = lstatSync(path);
  check(
    stat.isFile() && stat.nlink === 1 && realpathSync.native(path) === path,
  );
  return path;
}
const secret =
  /secret|credential|password|passwd|token|private|api[_-]?key|(?:^|[._/-])(?:env|keys?|auth|id_rsa|pem|keystore)(?:[._/-]|$)/i;
function source(file: unknown): asserts file is string {
  check(
    typeof file === "string" &&
      file.length <= 512 &&
      /^src\/(?:[a-zA-Z0-9_-]+\/)*[a-zA-Z0-9_-]+\.(?:rs|json|md)$/.test(file) &&
      !secret.test(file),
  );
}
// Metadata only. This map cannot read or authorize access to source files.
export function readManifest(root: string, expectedProject: string) {
  check(isAbsolute(root) && realpathSync.native(root) === resolve(root));
  const manifest = regular(root, "studio.bindings.json");
  check(lstatSync(manifest).size <= 65536);
  const data: unknown = JSON.parse(readFileSync(manifest, "utf8"));
  check(
    record(data) &&
      ((data.version === 1 && Object.keys(data).length === 3) ||
        (data.version === 2 &&
          Object.keys(data).every((k) =>
            [
              "components",
              "project",
              "version",
              "system",
              "writers",
              "resources",
              "references",
            ].includes(k),
          ))) &&
      typeof expectedProject === "string" &&
      /^[\w-]+$/.test(expectedProject) &&
      data.project === expectedProject &&
      record(data.components),
  );
  const entries = new Map<string, readonly string[]>();
  for (const [key, files] of Object.entries(data.components)) {
    check(
      ((data.version === 2 &&
        /^[a-z-]+\/\["[\w.-]+",(?:"[\w.-]+"|null)\]$/.test(key)) ||
        /^step\/\["[\w.-]+","[\w.-]+"\]$/.test(key) ||
        /^[a-z][\w-]*\/[\w-]+(?:\.[\w-]+)*$/.test(key)) &&
        Array.isArray(files) &&
        files.length > 0 &&
        new Set(files).size === files.length,
    );
    for (const file of files) {
      source(file);
      if (data.version === 2)
        check(files.length === 1 && file.startsWith("src/agent360_src/"));
    }
    entries.set(key, Object.freeze(files));
  }
  check(entries.size);
  return entries;
}
// Trusted local developer configuration. Reload for every request.
// The returned path is for immediate use, never a durable write authorization.
export function loadProjectBindings(
  root: string,
  expectedProject: string,
): ProjectBindings {
  try {
    const entries = readManifest(root, expectedProject);
    for (const files of entries.values())
      for (const file of files) regular(root, file);
    return {
      project: expectedProject,
      files: (key) => entries.get(key) ?? [],
      resolve(key, relative) {
        check(entries.get(key)?.includes(relative));
        try {
          return regular(root, relative);
        } catch {
          throw new Error("Studio source unavailable");
        }
      },
    };
  } catch {
    throw new Error("Invalid or unavailable Studio project bindings");
  }
}
