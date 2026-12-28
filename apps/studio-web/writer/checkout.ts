import {
  creationInventory,
  entry,
  generate,
  wire,
  type Creation,
} from "../src/api/creation.ts";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { lstatSync, readFileSync, realpathSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { readManifest } from "../src/api/project-bindings.server.ts";
import type { Checkout, SourceFile, Sources } from "../src/api/checkout.ts";

export type Role = "prompt" | "creator" | "author" | "reviewer" | "operator";
export type Binding = {
  root: string;
  directory: string;
  repository: string;
  project: string;
  application: string;
  target: string;
  policy: string;
  role: Role;
  routeTargets?: Record<string, string[]>;
  legacy?: boolean;
  workspace?: boolean;
  // Only host-approved auxiliary files can supplement a project's manifest.
  additional?: Record<string, string[]>;
};
export type Caller = {
  actor: string;
  session: string;
  tenant: string;
  environment: string;
  project: string;
  application: string;
  generation: number;
  author: boolean;
  keys: string[];
  sources?: Sources;
  revision?: string;
  directory?: string;
};
export class Rejected extends Error {
  status: number;
  constructor(status: number) {
    super("Local source request denied");
    this.status = status;
  }
}
export function check(ok: unknown, status = 403): asserts ok {
  if (!ok) throw new Rejected(status);
}
export function hash(value: unknown) {
  return createHash("sha256").update(JSON.stringify(value)).digest("hex");
}
export function safe(text: unknown): asserts text is string {
  check(
    typeof text === "string" &&
      Buffer.byteLength(text) <= 262144 &&
      !/[\x00-\x08\x0b\x0c\x0e-\x1f\ufffd]|\r(?!\n)|-----BEGIN .*PRIVATE KEY|(?:secret|password|passwd|credential|api[_-]?key|token|cookie|authorization|conversation_history|runtime_payload|run_payload|messages|transcript)["']?\s*(?::\s*&?str\s*)?[:=]\s*\S|bearer\s+[a-z0-9._-]{8,}|[a-z][\w+.-]*:\/\/[^\s/]*@|(?:sk-[\w-]{16,}|AIza[\w-]{30,}|xox[baprs]-[\w-]+|gh[pousr]_[\w]{20,}|github_pat_\w+|AKIA[A-Z0-9]{16})/i.test(
        text,
      ),
  );
}
export function select(bindings: Binding[], c: Caller) {
  check(
    c.tenant === "local" &&
      c.environment === "development" &&
      c.actor &&
      c.session,
  );
  const found = bindings.filter(
    (b) => b.application === c.application && b.project === c.project,
  );
  check(found.length === 1);
  const b = found[0];
  check(
    /^[\w.-]+\/[\w.-]+$/.test(b.repository) &&
      /^[\w./-]+$/.test(b.target) &&
      !b.target.includes("..") &&
      b.policy,
  );
  check(
    b.directory === "." ||
      b.directory.split("/").every((p) => /^[\w-][\w.-]*$/.test(p)),
  );
  safe(b.repository);
  safe(b.target);
  check(b.root.startsWith("/") && realpathSync.native(b.root) === b.root);
  if (b.workspace) {
    const path = resolve(b.root, "agent360.workspace.toml");
    const stat = lstatSync(path);
    check(
      c.directory === b.directory &&
        !b.legacy &&
        stat.isFile() &&
        stat.nlink === 1 &&
        stat.size <= 262144 &&
        realpathSync.native(path) === path,
      409,
    );
    check(
      c.revision ===
        createHash("sha256").update(readFileSync(path)).digest("hex"),
      409,
    );
  } else check(c.revision === undefined && c.directory === undefined);
  const base = resolve(b.root, b.directory);
  for (const dir of [base, resolve(b.root, ".git"), resolve(base, "src")]) {
    check(realpathSync.native(dir) === dir && lstatSync(dir).isDirectory());
  }
  if (!b.legacy) {
    const dir = resolve(base, "src/agent360_src");
    check(realpathSync.native(dir) === dir && lstatSync(dir).isDirectory());
  }
  return b;
}

export function grants(role: Role, author: boolean) {
  return {
    read: role !== "operator",
    prompt: author && (role === "prompt" || role === "creator" || role === "author"),
    code: author && role === "author",
    submit: false,
    review: false,
    deploy: false,
  };
}
function git(root: string, ...args: string[]) {
  return execFileSync(
    "git",
    [
      "--no-optional-locks",
      "-c",
      "safe.directory=" + root,
      "-c",
      "core.fsmonitor=false",
      "-c",
      "core.hooksPath=/dev/null",
      "-c",
      "core.untrackedCache=false",
      "--literal-pathspecs",
      ...args,
    ],
    {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 4194304,
      timeout: 4000,
      env: {
        PATH: process.env.PATH,
        HOME: "/nonexistent",
        GIT_CONFIG_NOSYSTEM: "1",
        GIT_CONFIG_GLOBAL: "/dev/null",
        GIT_TERMINAL_PROMPT: "0",
        GIT_ALLOW_PROTOCOL: "",
        GIT_NO_LAZY_FETCH: "1",
      },
    },
  );
}
export function approved(file: string) {
  check(
    (/^src\/(?:[\w-]+\/)*[\w-]+\.(?:rs|json|md)$/.test(file) ||
      file === "studio.bindings.json") &&
      !/(?:secret|credential|password|passwd|token|private|api[_-]?key|(?:^|[._/-])(?:env|keys?|auth|id_rsa|pem|keystore|target|generated|runtime|transcripts?|logs?|sessions?|runs?|history|payloads?|credentials)(?:[._/-]|$))/i.test(
        file,
      ),
  );
}
export function read(base: string, file: string): string | null {
  approved(file);
  const path = resolve(base, file);
  check(realpathSync.native(dirname(path)) === dirname(path));
  const stat = lstatSync(path, { throwIfNoEntry: false });
  if (!stat) return null;
  check(
    stat.isFile() &&
      stat.nlink === 1 &&
      stat.size <= 262144 &&
      realpathSync.native(path) === path,
  );
  const text = readFileSync(path, "utf8");
  safe(text);
  return text;
}
export function inspect(b: Binding, c: Caller) {
  const { root, directory, repository, target } = b,
    base = resolve(root, directory);
  const rights = grants(b.role, c.author);
  check(rights.read && (c.author || b.role === "reviewer"));
  const prefix = directory === "." ? "" : directory + "/";
  const run = (...args: string[]) => git(root, ...args);
  check(run("rev-parse", "--show-toplevel").trim() === root);
  // A repository configured to run external clean filters is outside this writer's trust model.
  check(
    !run("config", "--local", "--name-only", "--list")
      .split("\n")
      .some((k) =>
        /^(filter\.|include|core\.worktree|core\.attributesfile)/i.test(k),
      ),
  );
  const commit = run("rev-parse", "--verify", "HEAD^{commit}").trim();
  const head = run("rev-parse", "--abbrev-ref", "HEAD").trim();
  const branch = head === "HEAD" ? null : head;
  check(
    /^[a-f0-9]{40,64}$/.test(commit) && (!branch || /^[\w./-]+$/.test(branch)),
  );
  if (branch) safe(branch);
  const index = run("ls-files", "--stage", "-z");
  const manifest = readManifest(base, b.application);
  const mapText = read(base, "studio.bindings.json");
  check(mapText);
  const version = JSON.parse(mapText).version;
  const descriptors = c.sources?.entries;
  if (version === 2 || descriptors) {
    check(
      version === 2 &&
        descriptors &&
        c.sources?.version === 2 &&
        c.sources.project === b.application &&
        !b.additional,
      409,
    );
    check(
      createHash("sha256").update(mapText).digest("hex") ===
        c.sources.index_digest,
      409,
    );
    for (const [key, paths] of manifest)
      check(descriptors[key]?.files[0]?.path === paths[0], 409);
    manifest.clear();
    for (const [key, d] of Object.entries(descriptors)) {
      for (const f of d.files) {
        check(f.path.startsWith("src/agent360_src/") && f.owners.includes(key));
        check(
          f.owners.every((o) =>
            descriptors[o]?.files.some(
              (other) => other.path === f.path && other.digest === f.digest,
            ),
          ),
        );
      }
      manifest.set(
        key,
        d.files.map((f) => f.path),
      );
    }
  }
  const owners = new Map<string, string[]>();
  for (const [key, files] of [
    ...manifest,
    ...Object.entries(b.additional ?? {}),
  ]) {
    for (const file of files) {
      approved(file);
      check(
        b.legacy ||
          file.startsWith("src/agent360_src/") ||
          [
            "src/agent360_src.rs",
            "src/application.rs",
            "src/studio.json",
            "studio.bindings.json",
          ].includes(file) ||
          !!b.additional?.[key]?.includes(file),
      );
      const list = owners.get(file) ?? [];
      if (!list.includes(key)) list.push(key);
      owners.set(file, list);
    }
  }
  const available = new Set(c.keys);
  if (!descriptors) available.add("configuration/defaults");
  const mapped = new Map<string, string[]>();
  const paths: Checkout["paths"] = Object.create(null);
  for (const [file, keys] of owners) {
    if (!keys.every((k) => available.has(k))) continue;
    if (file.endsWith(".md") && !isPrompt(file, keys)) continue;
    if (keys.some((k) => k.startsWith("prompt/")) && !isPrompt(file, keys))
      continue;
    if ((b.role === "prompt" || b.role === "creator") && !isPrompt(file, keys))
      continue;
    mapped.set(prefix + file, keys);
    for (const key of keys) {
      if (descriptors && descriptors[key].files[0].path !== file) continue;
      (paths[key] ??= []).push(prefix + file);
    }
  }
  const writers: NonNullable<Checkout["writers"]> = Object.create(null),
    blocked: NonNullable<Checkout["blocked"]> = Object.create(null);
  const pairs: NonNullable<Checkout["pairs"]> = Object.create(null);
  if (descriptors) {
    for (const [key, files] of Object.entries(paths)) {
      const entry = descriptors[key];
      writers[key] = entry.writer;
      const reason = files
        .flatMap((f) => mapped.get(f)!)
        .map((k) => descriptors[k].read_only)
        .find(Boolean);
      if (reason || !entry.writer)
        blocked[key] = reason || "No approved writer";
      if (entry.writer === "route-pair") {
        blocked[key] =
          "Destination changes need explicit route access and matching project sources.";
        if (
          !entry.pair ||
          !rights.code ||
          entry.read_only ||
          !key.startsWith("route/") ||
          files.length !== 1
        )
          continue;
        const [id, agent] = JSON.parse(key.slice(6));
        const allowed = b.routeTargets?.[id];
        if (agent !== null || !Array.isArray(allowed) || !allowed.length)
          continue;
        const current = (owner: string) => {
          const file = descriptors[owner]?.files[0];
          if (!file || !paths[owner]?.includes(prefix + file.path))
            return false;
          const text = read(base, file.path);
          return (
            text !== null &&
            createHash("sha256").update(text).digest("hex") === file.digest
          );
        };
        if (
          !current(key) ||
          !current("trigger/" + id) ||
          !current("workflow/" + entry.pair.workflow)
        )
          continue;
        const choices = Object.fromEntries(
          Object.entries(entry.pair.choices).filter(
            ([name]) =>
              name !== entry.pair!.workflow &&
              allowed.includes(name) &&
              current("workflow/" + name),
          ),
        );
        if (!Object.keys(choices).length) continue;
        pairs[key] = { ...entry.pair, choices };
        delete blocked[key];
      }
      if (entry.writer === "trigger" && key !== "registration/triggers")
        blocked[key] =
          "Use the trigger registration editor to review all affected files.";
    }
    const registry = "registration/triggers";
    if (paths[registry] && paths["registration/routes"]) {
      const related = Object.keys(descriptors).filter(
        (k) => descriptors[k].writer === "trigger",
      );
      if (
        related.every(
          (k) =>
            paths[k] &&
            paths[k].every((path) =>
              mapped.get(path)!.every((o) => !descriptors[o].read_only),
            ) &&
            (k === registry || blocked[k]?.startsWith("Use the trigger")),
        )
      ) {
        paths[registry] = [...new Set(related.flatMap((k) => paths[k]))];
      } else delete paths[registry];
    }
    if (!paths["registration/routes"]) delete paths[registry];
    const defaults = "configuration/defaults";
    for (const agent of Object.keys(paths).filter((k) =>
      k.startsWith("agent/"),
    )) {
      const id = agent.slice(6),
        prompt = "prompt/" + id;
      if (
        paths[prompt] &&
        paths[defaults] &&
        !blocked[defaults] &&
        !blocked[prompt] &&
        !blocked[agent] &&
        rights.code
      ) {
        paths["restore/" + id] = [...paths[defaults], ...paths[prompt]];
        writers["restore/" + id] = "settings";
      }
    }
  }
  // Validate the entire declaration before narrowing disclosure by principal.
  const declared = new Set(
    [...owners.keys(), "studio.bindings.json"].map((f) => prefix + f),
  );
  for (const row of index.split("\0")) {
    const [mode, path] = row.split("\t");
    if (!path) continue;
    if (mode.startsWith("160000 "))
      check(![...declared].some((f) => f.startsWith(path + "/")));
    if (declared.has(path))
      check(/^100(?:644|755) [a-f0-9]+ 0$/.test(mode), 409);
  }
  const changes: Checkout["changes"] = [];
  const raw = run(
    "status",
    "--porcelain=v1",
    "-z",
    "--no-renames",
    "--untracked-files=all",
    "--ignore-submodules=all",
    "--",
    prefix + "src",
    prefix + "studio.bindings.json",
  );
  for (const row of raw.split("\0")) {
    const path = row.slice(3);
    if (!mapped.has(path) && path !== prefix + "studio.bindings.json") continue;
    for (const [i, code] of [...row.slice(0, 2)].entries()) {
      if (code === " " || (i === 1 && code === "?")) continue;
      changes.push({
        path,
        state: code === "?" ? "untracked" : i ? "unstaged" : "staged",
        kind:
          code === "D"
            ? "removed"
            : code === "A" || code === "?"
              ? "added"
              : "modified",
      });
    }
  }
  const stamp = [root, base, root + "/.git"].map((path) => {
    const s = lstatSync(path);
    return [s.dev, s.ino];
  });
  const identity = hash([
    b,
    ...(b.workspace ? [c.revision] : []),
    stamp,
    branch,
    commit,
    mapText,
    c.generation,
    c.author,
    Object.keys(paths).sort(),
    c.sources,
  ]);
  const owner = "application/" + c.application;
  const context: Checkout = {
    repository,
    directory,
    branch,
    target,
    commit,
    identity,
    changes,
    paths,
    ...(descriptors ? { writers, blocked, pairs } : {}),
    writable: rights.prompt && branch === target,
    createRust: !!(
      (rights.code || (c.author && b.role === "creator")) &&
      descriptors &&
      branch === target &&
      descriptors[owner]?.files[0]?.path === entry &&
      owners.get(entry)?.includes(owner) &&
      Object.keys(descriptors).every((k) => available.has(k)) &&
      !descriptors["registration/triggers"]
    ),
  };
  function sourceFile(file: string, keys: string[]): SourceFile {
    const path = prefix + file;
    for (
      let dir = dirname(resolve(root, path));
      dir !== root;
      dir = dirname(dir)
    ) {
      check(!lstatSync(dir + "/.git", { throwIfNoEntry: false }));
    }
    return {
      id: hash([path, keys]),
      path,
      owners: keys,
      text: read(base, file),
    };
  }
  const files = (key: string): SourceFile[] => {
    check(Object.hasOwn(paths, key));
    check(
      paths[key].length <=
        (descriptors && key === "registration/triggers" ? 128 : 16),
    );
    return paths[key].map((path) => {
      const keys = mapped.get(path)!;
      const file = path.slice(prefix.length);
      check(rights.code || isPrompt(file, keys) || b.role === "reviewer");
      return sourceFile(file, keys);
    });
  };
  function newTrigger(id: string): SourceFile {
    check(
      rights.code &&
        descriptors &&
        paths["registration/triggers"] &&
        /^[a-z][a-z0-9-]{0,62}$/.test(id),
    );
    const file = "src/agent360_src/triggers/" + id + ".json";
    const path = prefix + file;
    check(
      !declared.has(path) &&
        !run("ls-files", "--", path) &&
        read(base, file) === null,
      409,
    );
    check(
      !lstatSync(dirname(resolve(base, file)) + "/.git", {
        throwIfNoEntry: false,
      }),
    );
    return {
      id: hash([path, id]),
      path,
      text: null,
      owners: ["trigger/" + id, "registration/triggers"],
    };
  }
  // A creation request can only add generated modules and insert selections.
  // The protected route destination editor and arbitrary source patches never
  // receive permission to edit project.rs via this capability.
  function creation(input: Creation) {
    check(context.createRust && descriptors);
    // The creator can review this one registration diff without exposing
    // project.rs to the ordinary open, save or patch endpoints.
    const project = sourceFile(entry, owners.get(entry)!);
    check(
      project?.text &&
        createHash("sha256").update(project.text).digest("hex") ===
          descriptors[owner].files[0].digest,
      409,
    );
    const inventory = creationInventory(descriptors);
    let plan, after;
    try {
      plan = generate(input, inventory);
      after = wire(project.text, plan);
    } catch {
      throw new Rejected(422);
    }
    const targets = [project];
    const edits = [{ id: project.id, next: after }];
    for (const [file, next] of Object.entries(plan.modules)) {
      approved(file);
      const path = prefix + file;
      check(!declared.has(path) && !run("ls-files", "--", path), 409);
      for (
        let dir = dirname(resolve(base, file));
        dir !== base;
        dir = dirname(dir)
      ) {
        check(!lstatSync(dir + "/.git", { throwIfNoEntry: false }));
      }
      const parent = dirname(resolve(base, file));
      // A starter checkout may have no triggers directory yet.
      if (
        parent !== resolve(base, "src/agent360_src/triggers") ||
        lstatSync(parent, { throwIfNoEntry: false })
      )
        check(read(base, file) === null, 409);
      const id = hash([path, owner]);
      targets.push({ id, path, owners: [owner], text: null });
      edits.push({ id, next });
    }
    return { targets, edits };
  }
  return {
    context,
    creation,
    files,
    newTrigger,
    stamp: hash([identity, index, changes]),
    prefix,
  };
}
export function isPrompt(file: string, owners: string[]) {
  return file.endsWith(".md") && owners.every((k) => k.startsWith("prompt/"));
}
