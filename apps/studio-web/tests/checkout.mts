import test from "node:test";
import { statSync } from "node:fs";
import assert from "node:assert/strict";
import {
  mkdtempSync,
  realpathSync,
  mkdirSync,
  rmSync,
  writeFileSync,
  readFileSync,
  symlinkSync,
  linkSync,
  unlinkSync,
} from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { database, Writer } from "./migration/writer.ts";
import { replaceFiles } from "./migration/journal.ts";
import { grants, select } from "./migration/checkout.ts";

const prompt = "src/agent360_src/agents/prompts/demo.md",
  code = "src/agent360_src/tools/demo.rs",
  settings = "src/studio.json",
  key = "prompt/demo";
function fixture(t) {
  const root = mkdtempSync(realpathSync(tmpdir()) + "/agent360-source-");
  const git = (...args) =>
    execFileSync("git", args, {
      cwd: root,
      encoding: "utf8",
      env: {
        PATH: process.env.PATH,
        GIT_CONFIG_NOSYSTEM: "1",
        GIT_CONFIG_GLOBAL: "/dev/null",
      },
    });
  const db = database(
    ":memory:",
    "../../packages/storage/migrations/source_reviews.sql",
  );
  t.after(() => {
    db.close();
    rmSync(root, { recursive: true, force: true });
  });
  git("init", "-q", "-b", "feature");
  const base = root + "/demo/";
  function setup(dir) {
    for (const g of [
      "agents/prompts",
      "workflows",
      "steps",
      "tools",
      "surfaces",
    ])
      mkdirSync(dir + "src/agent360_src/" + g, { recursive: true });
    writeFileSync(dir + prompt, "before\r\n");
    writeFileSync(dir + code, "fn before() {}\n");
    writeFileSync(dir + settings, "{}\n");
    writeFileSync(
      dir + "studio.bindings.json",
      JSON.stringify({
        version: 1,
        project: "demo",
        components: {
          [key]: [prompt],
          "tool/demo": [code],
          "configuration/defaults": [settings],
        },
      }),
    );
  }
  setup(base);
  git("add", ".");
  git(
    "-c",
    "user.name=Fixture",
    "-c",
    "user.email=fixture@example.invalid",
    "commit",
    "-qm",
    "base",
  );
  const b = {
    root,
    directory: "demo",
    repository: "local/demo",
    project: "default",
    application: "demo",
    target: "feature",
    policy: "1",
    role: "author",
  };
  const c = {
    actor: "local",
    tenant: "local",
    session: "current",
    project: "default",
    environment: "development",
    application: "demo",
    generation: 1,
    author: true,
    keys: [key, "tool/demo"],
  };
  const w = new Writer(db, [b]);
  const request = (action, config = {}, ticket, owner = key) =>
    w.execute(c, { action: "git-" + action, key: owner, config, ticket });
  function plan() {
    const { base, files } = request("open");
    const edits = [{ id: files[0].id, next: "after\n" }];
    const { draft } = request("save", { base, edits });
    const config = { base, revision: draft.revision };
    const review = request("review", config);
    return {
      config,
      review,
      apply: () => request("apply", config, review.ticket),
    };
  }
  return { root, base, setup, db, b, c, w, git, request, plan };
}
test("scope, grants, same-named projects and detached discovery", (t) => {
  const { b, c, w, git, root, setup, request } = fixture(t);
  assert.throws(() => select([b, b], c));
  for (const changes of [
    { directory: "../" },
    { root: root + "/demo" },
    { directory: "missing" },
  ])
    assert.throws(() => select([{ ...b, ...changes }], c));
  for (const changes of [
    { tenant: "other" },
    { environment: "production" },
    { project: "other" },
  ])
    assert.throws(() => select([b], { ...c, ...changes }));
  assert.equal(request("status").directory, "demo");
  setup(root + "/other/");
  w.bindings.push({ ...b, project: "other", directory: "other" });
  c.project = "other";
  assert.equal(request("open").files[0].path, "other/" + prompt);
  git("checkout", "--detach", "-q");
  assert.equal(request("status").writable, false);
  assert.equal(request("status").branch, null);
  for (const role of ["author", "prompt", "operator", "reviewer"]) {
    b.role = role;
    c.project = "default";
    const g = grants(role, true);
    assert.equal(g.code, role === "author");
    assert.equal(g.prompt, ["author", "prompt"].includes(role));
    assert.equal(g.review || g.submit || g.deploy, false);
    if (["operator", "prompt"].includes(role))
      assert.throws(() => request("open", {}, null, "tool/demo"));
  }
});
test("draft, reviewed GTM-style prompt, staging and manual developer refresh", (t) => {
  const { git, base, request, plan, w, db, b, c } = fixture(t);
  writeFileSync(base + code, "staged");
  git("add", ".");
  writeFileSync(base + code, "more");
  writeFileSync(base + "other", "untracked");
  const staged = git("diff", "--cached"),
    head = git("rev-parse", "HEAD");
  const mode = statSync(base + prompt).mode;
  const { review, apply } = plan();
  assert.equal(readFileSync(base + prompt, "utf8"), "before\r\n");
  assert.equal(review.diff[0].next, "after\r\n");
  assert.deepEqual(
    review.context.changes.map((x) => x.state),
    ["staged", "unstaged"],
  );
  assert.equal(
    new Writer(db, [b]).execute(c, { action: "git-open", key }).draft.revision,
    review.draft.revision,
  );
  apply();
  assert.throws(apply);
  assert.equal(statSync(base + prompt).mode, mode);
  assert.equal(git("diff", "--cached"), staged);
  assert.equal(git("rev-parse", "HEAD"), head);
  assert.equal(readFileSync(base + code, "utf8"), "more");
  assert.equal(readFileSync(base + "other", "utf8"), "untracked");
  assert.equal(readFileSync(base + prompt, "utf8"), "after\r\n");
  assert.match(git("diff", "--", "demo/" + prompt), /\+after/);
  writeFileSync(base + prompt, "external\n");
  assert.equal(request("open").files[0].text, "external\n");
  assert.equal(
    w.db.prepare("SELECT state FROM agent360_source_reviews").get().state,
    "applied",
  );
  assert.doesNotMatch(
    JSON.stringify(db.prepare("SELECT * FROM agent360_source_audit").all()),
    /before|after|external/,
  );
});
for (const mutation of [
  "index",
  "file",
  "branch",
  "mapping",
  "head",
  "session",
  "authorization",
  "draft",
  "project",
  "policy",
  "expiry",
]) {
  test("reject stale " + mutation + " and retain draft", (t) => {
    const { git, base, c, b, plan, request, w } = fixture(t);
    const { apply, review, config } = plan();
    if (mutation === "index") {
      writeFileSync(base + "other", "staged");
      git("add", ".");
    }
    if (mutation === "file") writeFileSync(base + prompt, "newer\n");
    if (mutation === "branch") git("checkout", "-qb", "new");
    if (mutation === "head")
      git(
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "--allow-empty",
        "-qm",
        "moved",
      );
    if (mutation === "mapping")
      writeFileSync(
        base + "studio.bindings.json",
        readFileSync(base + "studio.bindings.json", "utf8") + "\n",
      );
    if (mutation === "session") c.session = "other";
    if (mutation === "project") c.project = "other";
    if (mutation === "authorization") c.author = false;
    if (mutation === "policy") b.policy = "2";
    if (mutation === "expiry") w.tickets.get(review.ticket).until = 0;
    if (mutation === "draft")
      request("save", {
        ...config,
        edits: [{ id: review.files[0].id, next: "updated" }],
      });
    assert.throws(apply);
    assert.equal(
      readFileSync(base + prompt, "utf8"),
      mutation === "file" ? "newer\n" : "before\r\n",
    );
    if (mutation === "branch") git("switch", "-q", "feature");
    c.project = "default";
    c.author = true;
    assert.ok(request("open").draft);
  });
}
test("reject secrets, out-of-scope files, unsafe owners and links before capture", (t) => {
  const { base, b, request, db, git } = fixture(t);
  const open = request("open");
  for (const next of [
    "password=sentinel",
    "https://user:sentinel@example.invalid",
    '{"runtime_payload":"sentinel"}',
    "authorization: Bearer sentinel",
    "secret: sentinel",
  ]) {
    assert.throws(() =>
      request("save", {
        base: open.base,
        edits: [{ id: open.files[0].id, next }],
      }),
    );
  }
  assert.equal(db.prepare("SELECT count(*) n FROM drafts").get().n, 0);
  for (const path of [
    "../escape",
    "src/.env",
    "src/credentials.json",
    "src/runtime/state.json",
    "src/generated/a.rs",
  ]) {
    b.additional = { [key]: [path] };
    assert.throws(() => request("open"));
  }
  b.additional = { "agent/hidden": [prompt] };
  assert.throws(() => request("open"));
  b.additional = undefined;
  writeFileSync(base + prompt, "secret: sentinel");
  assert.throws(() => request("open"));
  unlinkSync(base + prompt);
  symlinkSync(base + settings, base + prompt);
  assert.throws(() => request("open"));
  unlinkSync(base + prompt);
  linkSync(base + settings, base + prompt);
  assert.throws(() => request("open"));
  assert.doesNotMatch(
    JSON.stringify(db.prepare("SELECT * FROM agent360_source_audit").all()),
    /sentinel|secret|credential/,
  );
  git(
    "update-index",
    "--add",
    "--cacheinfo",
    "160000," + git("rev-parse", "HEAD").trim() + ",demo/vendor",
  );
  b.additional = { [key]: ["src/vendor.rs"] };
  git(
    "update-index",
    "--add",
    "--cacheinfo",
    "160000," + git("rev-parse", "HEAD").trim() + ",demo/src/vendor.rs",
  );
  assert.throws(() => request("status"));
});
test("multi-file review, mapped addition and rollback on interruption", (t) => {
  const { b, request, base, db, git } = fixture(t);
  b.additional = {
    "tool/demo": [settings, "src/agent360_src.rs", "src/application.rs"],
  };
  writeFileSync(base + "src/application.rs", "registered\n");
  const call = (op, config = {}, ticket) =>
    request(op, config, ticket, "tool/demo");
  const open = call("open");
  const edits = open.files.map((f, i) => ({
    id: f.id,
    next: ["fn new() {}\n", '{"version":2}\n', "registered\n", null][i],
  }));
  const { draft } = call("save", { base: open.base, edits });
  const config = { base: open.base, revision: draft.revision };
  const review = call("review", config);
  assert.deepEqual(
    review.diff.map((d) => d.kind),
    ["modified", "modified", "renamed to", "renamed from"],
  );
  assert.deepEqual(review.diff[1].owners, [
    "configuration/defaults",
    "tool/demo",
  ]);
  const before = git("status", "--porcelain");
  let n = 0;
  assert.throws(() =>
    replaceFiles(db, base.slice(0, -1), "test", "demo/", review.diff, () => {
      if (++n === 3) throw Error("interrupted");
    }),
  );
  assert.equal(n, 3);
  assert.equal(git("status", "--porcelain"), before);
  assert.equal(readFileSync(base + code, "utf8"), "fn before() {}\n");
  call("apply", config, review.ticket);
  assert.equal(
    readFileSync(base + "src/agent360_src.rs", "utf8"),
    "registered\n",
  );
  assert.ok(call("status").changes.some((x) => x.state === "untracked"));
});

test("recovery leaves a third-party edit intact and rolls back the other outputs", (t) => {
  const { request, base, db, b } = fixture(t);
  b.additional = { "tool/demo": [settings] };
  const open = request("open", {}, null, "tool/demo");
  const edits = open.files.map((f, i) => ({
    id: f.id,
    next: i ? '{"version":2}\n' : "fn changed() {}\n",
  }));
  const { draft } = request(
    "save",
    { base: open.base, edits },
    null,
    "tool/demo",
  );
  const review = request(
    "review",
    { base: open.base, revision: draft.revision },
    null,
    "tool/demo",
  );
  let n = 0;
  assert.throws(() =>
    replaceFiles(db, base.slice(0, -1), "test", "demo/", review.diff, () => {
      if (++n === 2) {
        writeFileSync(base + settings, '{"external":true}\n');
        throw Error("stop");
      }
    }),
  );
  assert.equal(n, 2);
  assert.equal(readFileSync(base + settings, "utf8"), '{"external":true}\n');
  assert.equal(readFileSync(base + code, "utf8"), "fn before() {}\n");
  assert.equal(db.prepare("SELECT COUNT(*) n FROM recovery").get().n, 1);
});
test("prompt grant rejects Rust even under a misleading prompt key", (t) => {
  const { base, b, request, db } = fixture(t);
  b.role = "prompt";
  writeFileSync(
    base + "studio.bindings.json",
    JSON.stringify({
      version: 1,
      project: "demo",
      components: { [key]: [code] },
    }),
  );
  assert.throws(() => request("open"));
  assert.equal(
    db.prepare("SELECT outcome FROM agent360_source_audit").get().outcome,
    "denied",
  );
});
