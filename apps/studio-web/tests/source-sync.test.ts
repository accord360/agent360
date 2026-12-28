import { beforeEach, afterEach, test, expect } from "bun:test";
import {
  mkdtempSync,
  realpathSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
  symlinkSync,
  rmSync,
  linkSync,
  unlinkSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { sync, allowed } from "./migration/source-sync.server";
import type { Command } from "../src/api";
const token = "fixture-only-developer-12345",
  url = new URL("http://127.0.0.1:3612");
const app = {
  application: "sample",
  workspace: {
    tenant: "local",
    project: "default",
    environment: "development",
  },
  generation: 1,
  release: "test",
};
const saved = { ...process.env };
let root: string,
  path: string,
  edit = true,
  generation = 1;
beforeEach(() => {
  root = mkdtempSync(realpathSync(tmpdir()) + "/studio-");
  mkdirSync(root + "/src");
  path = root + "/src/logic.rs";
  writeFileSync(path, "fn original() {}\n");
  writeFileSync(root + "/src/settings.json", "{}\n");
  writeFileSync(root + "/src/hello.md", "hello\n");
  writeFileSync(
    root + "/studio.bindings.json",
    JSON.stringify({
      version: 1,
      project: "sample",
      components: {
        "agent/a": ["src/logic.rs"],
        "configuration/defaults": ["src/settings.json"],
        "prompt/a": ["src/hello.md"],
      },
    }),
  );
  Object.assign(process.env, {
    AGENT360_SOURCE_ROOT: root,
    AGENT360_SOURCE_SYNC: "1",
    AGENT360_DEVELOPER_TOKEN: token,
    STUDIO_ORIGIN: url.origin,
    AGENT360_SOURCE_PROJECT: "default",
  });
  edit = true;
  generation = 1;
});
afterEach(() => {
  rmSync(root, { recursive: true, force: true });
  for (const k of [
    "AGENT360_SOURCE_ROOT",
    "AGENT360_SOURCE_SYNC",
    "AGENT360_DEVELOPER_TOKEN",
    "STUDIO_ORIGIN",
    "AGENT360_SOURCE_PROJECT",
  ])
    if (saved[k] === undefined) delete process.env[k];
    else process.env[k] = saved[k];
});
const args = {
  path: "src/logic.rs",
  original: "fn original() {}\n",
  next: "fn edited() {}\n",
};
function run(
  action: Command["action"],
  ticket?: string,
  key = "agent/a",
  session = "a",
  config: Record<string, unknown> = args,
) {
  return sync(
    { action, key, ticket, config, base: 1 },
    session,
    token,
    url,
    async (path) => {
      if (path === "application") return app;
      if (path === "capabilities") return { edit, full_catalog: true };
      if (path === "components/agent/a/versions")
        return {
          versions: [
            {
              revision: 2,
              descriptor: { kind: "agent", id: "a", config: { name: "older" } },
            },
          ],
        };
      if (path.startsWith("components/"))
        return {
          generation,
          source_default: config.deleted ? { name: "old" } : null,
          component: {
            config: key === "prompt/a" ? { text: "updated" } : { name: "new" },
          },
          default: key === "prompt/a" ? { text: "hello" } : { name: "old" },
        };
      throw Error();
    },
  );
}
test("project identity and local developer authority", () => {
  expect(allowed(token, url, app)).toBe(true);
  expect(allowed(token, new URL("https://example.org"), app)).toBe(false);
  expect(allowed("other", url, app)).toBe(false);
  expect(allowed(token, url, { ...app, application: "other" })).toBe(false);
  for (const change of [
    { tenant: "other" },
    { project: "other" },
    { environment: "production" },
  ])
    expect(
      allowed(token, url, {
        ...app,
        workspace: { ...app.workspace, ...change },
      }),
    ).toBe(false);
});
test("reviewed source writes are exact and single use", async () => {
  const { ticket } = (await run("source-review")) as { ticket: string };
  expect(readFileSync(path, "utf8")).toBe(args.original);
  await run("source-save", ticket);
  expect(readFileSync(path, "utf8")).toBe(args.next);
  await expect(run("source-save", ticket)).rejects.toThrow();
});
for (const reason of ["session", "generation", "disk", "edit", "payload"])
  test("reject changed " + reason, async () => {
    const { ticket } = (await run("source-review")) as { ticket: string };
    if (reason === "generation") generation++;
    if (reason === "disk") writeFileSync(path, "mine");
    if (reason === "edit") edit = false;
    const before = readFileSync(path, "utf8");
    await expect(
      run(
        "source-save",
        ticket,
        "agent/a",
        reason === "session" ? "b" : "a",
        reason === "payload" ? { ...args, next: "other" } : args,
      ),
    ).rejects.toThrow();
    expect(readFileSync(path, "utf8")).toBe(before);
  });
test("arbitrary files, embedded credentials and links are denied", async () => {
  await expect(
    run("source-review", undefined, "agent/a", "a", {
      ...args,
      path: "../.env",
    }),
  ).rejects.toThrow();
  writeFileSync(path, 'const API_KEY: &str = "fictional";');
  await expect(run("source-files")).rejects.toThrow();
  for (const link of [symlinkSync, linkSync]) {
    unlinkSync(path);
    link(root + "/src/hello.md", path);
    expect(allowed(token, url, app)).toBe(false);
  }
});
test("active configuration and prompts use distinct targets with conflict checks", async () => {
  for (const key of ["agent/a", "prompt/a"]) {
    const { ticket } = (await run("sync-preview", undefined, key)) as {
      ticket: string;
    };
    await run("sync-apply", ticket, key);
  }
  expect(JSON.parse(readFileSync(root + "/src/settings.json", "utf8"))).toEqual(
    { "agent/a": { name: "new" } },
  );
  expect(readFileSync(root + "/src/hello.md", "utf8")).toBe("updated\n");
  writeFileSync(root + "/src/hello.md", "local edit");
  await expect(run("sync-preview", undefined, "prompt/a")).rejects.toThrow();
});
test("selected historical fields preserve unrelated edits and require an unchanged preview", async () => {
  const file = root + "/src/settings.json";
  const dirty =
    JSON.stringify({ "agent/a": { name: "old", other: "keep" } }, null, 2) +
    "\n";
  writeFileSync(file, dirty);
  const config = { revision: 2, fields: ["name"] };
  const preview = async () =>
    (await run("sync-preview", undefined, "agent/a", "a", config)) as {
      ticket: string;
    };
  const cancelled = await preview();
  expect(readFileSync(file, "utf8")).toBe(dirty);
  await expect(
    run("sync-apply", cancelled.ticket, "agent/a", "a", { fields: ["name"] }),
  ).rejects.toThrow();
  const stale = await preview();
  writeFileSync(file, dirty.replace("keep", "changed"));
  await expect(
    run("sync-apply", stale.ticket, "agent/a", "a", config),
  ).rejects.toThrow();
  const reviewed = await preview();
  await run("sync-apply", reviewed.ticket, "agent/a", "a", config);
  expect(JSON.parse(readFileSync(file, "utf8"))["agent/a"]).toEqual({
    name: "older",
    other: "changed",
  });
  await expect(
    run("sync-preview", undefined, "agent/a", "a", { fields: ["other"] }),
  ).rejects.toThrow();
  await expect(
    run("sync-preview", undefined, "agent/a", "a", { revision: 3 }),
  ).rejects.toThrow();
});
test("failed atomic replacement discards staging and leaves the source intact", async () => {
  const fs = await import("node:fs");
  const { apply } = await import("./migration/source-sync.server");
  const original = readFileSync(path, "utf8");
  const files = fs.readdirSync(root + "/src");
  expect(() =>
    apply(
      { path, file: "src/logic.rs", text: original, next: "replacement" },
      () => {
        throw Error("fixture rename failure");
      },
    ),
  ).toThrow("fixture rename failure");
  expect(fs.readdirSync(root + "/src")).toEqual(files);
  expect(readFileSync(path, "utf8")).toBe(original);
});
test("do not recreate a locally deleted source entry", async () => {
  await expect(
    run("sync-preview", undefined, "agent/a", "a", { deleted: true }),
  ).rejects.toThrow();
  expect(readFileSync(root + "/src/settings.json", "utf8")).toBe("{}\n");
});
