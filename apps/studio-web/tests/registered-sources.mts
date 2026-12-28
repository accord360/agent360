// Run via cargo test -p agent360-gtm-agents review_compiled_sources_in_studio -- --ignored
// Rust supplies the actual compiled fixture, including shared ownership.
import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { database, Writer } from "./migration/writer.ts";

const compiled =
  process.env.AGENT360_TEST_SOURCES === "stdin"
    ? JSON.parse(readFileSync(0, "utf8"))
    : null;
const registry = "registration/triggers";
// Version-two projects with JSON registrations still use the original writer.
// Keep its upgrade coverage separate from GTM's Rust-owned route declarations.
function legacySources(base, sources) {
  const entries = sources.entries;
  const components = {};
  const digest = (path) => createHash("sha256").update(readFileSync(base + path)).digest("hex");
  const owners = new Map();
  function add(keys, name, value) {
    const path = "src/agent360_src/triggers/" + name + ".json";
    writeFileSync(base + path, JSON.stringify(value, null, 2) + "\n");
    for (const key of keys) {
      components[key] = [path];
      entries[key] = {
        version: 1, registered: true, writer: "trigger", read_only: null, schema: null,
        dependencies: [], files: [{ path, owners: keys, digest: digest(path) }],
      };
    }
    return path;
  }
  const targets = { "gtm-webhook": "gtm-flow", "lead-import": "lead-audit" };
  const routes = ["registration/routes"];
  const paths = {};
  for (const id of Object.keys(targets)) {
    paths[id] = add(["trigger/" + id], id, { kind: "webhook" });
    routes.push("route/" + JSON.stringify([id, null]));
  }
  add([registry], "trigger-sources", { sources: paths, retired: [] });
  add(routes, "routes", targets);
  for (const [key, entry] of Object.entries(entries))
    for (const f of entry.files) {
      if (!owners.has(f.path)) owners.set(f.path, []);
      owners.get(f.path).push(key);
    }
  for (const entry of Object.values(entries))
    for (const f of entry.files) f.owners = owners.get(f.path);
  const index = "studio.bindings.json";
  writeFileSync(base + index, JSON.stringify({ version: 2, project: sources.project, components }));
  sources.index_digest = digest(index);
}

function project(t, legacy = false, routeTargets, role = "author") {
  const root = mkdtempSync(realpathSync(tmpdir()) + "/studio-registry-");
  const base = root + "/demo/",
    source = starter ? starter + "/" : "../examples/gtm-agents/";
  const db = database(
    ":memory:",
    "../../packages/storage/migrations/source_reviews.sql",
  );
  t.after(() => {
    db.close();
    rmSync(root, { recursive: true, force: true });
  });
  mkdirSync(base);
  for (const file of ["src/agent360_src", "studio.bindings.json"])
    cpSync(source + file, base + file, { recursive: true });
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
  const sources = structuredClone(compiled);
  if (legacy) legacySources(base, sources);
  git("init", "-q", "-b", "feature");
  git("add", ".");
  git(
    "-c",
    "user.name=Test",
    "-c",
    "user.email=test@example.invalid",
    "commit",
    "-qm",
    "fixture",
  );
  const application = compiled.project,
    project = "default";
  const actor = {
    actor: "author",
    session: "private",
    tenant: "local",
    environment: "development",
    project,
    application,
    generation: 1,
    author: true,
    keys: Object.keys(sources.entries),
    sources,
  };
  const writer = new Writer(db, [
    {
      application,
      project,
      root,
      directory: "demo",
      repository: "local/demo",
      role,
      routeTargets,
      target: "feature",
      policy: "test",
    },
  ]);
  const request = (key, action = "open", config = {}, ticket) =>
    writer.execute(actor, { action: "git-" + action, key, config, ticket });
  function review(key, build) {
    const { base, files, draft: previous } = request(key);
    const { draft } = request(key, "save", {
      base,
      revision: previous?.revision,
      ...build(files),
    });
    const config = { base, revision: draft.revision };
    const result = request(key, "review", config);
    assert.deepEqual(result.diff, request(key, "review", config).diff);
    return {
      diff: result.diff,
      apply: () => request(key, "apply", config, result.ticket),
    };
  }
  return { base, actor, request, review, git, writer, root };
}
const starter = process.env.AGENT360_TEST_STARTER;
const suite = compiled && !starter ? test : test.skip;
const generated = compiled && starter ? test : test.skip;
generated(
  "generated SDK ownership supports scoped review and rejects index drift",
  (t) => {
    const { actor, base, git, request, review } = project(t);
    const entries = actor.sources.entries;
    const assignment = 'agent-tool/["analyst","double"]';
    assert.deepEqual(entries[assignment].dependencies, [
      "agent/analyst",
      "tool/double",
    ]);
    assert.equal(entries['agent-tool/["reader","double"]'], undefined);
    const edit =
      (suffix) =>
      ([file]) => ({ edits: [{ id: file.id, next: file.text + suffix }] });
    const tool = review("tool/double", edit("// reviewed\n"));
    assert.equal(tool.diff[0].path, "demo/src/agent360_src/tools/double.rs");
    for (const [key, entry] of Object.entries(entries)) {
      if (key.startsWith("workflow/") && entry.writer === "rust") {
        const reviewFlow = review(key, edit("// reviewed workflow\n"));
        assert.deepEqual(
          reviewFlow.diff[0].owners.sort(),
          entry.files[0].owners.sort(),
        );
        assert.equal(reviewFlow.diff[0].path, "demo/" + entry.files[0].path);
      }
      if (entry.writer === "json") {
        const reviewJson = review(key, edit("\n"));
        assert.equal(reviewJson.diff[0].path, "demo/" + entry.files[0].path);
      }
    }
    actor.keys = actor.keys.filter((key) => key !== assignment);
    assert.throws(() => request("agent/analyst"));
    const prompt = review("prompt/analyst", edit("Explain the result.\n"));
    assert.equal(prompt.diff.length, 1);
    prompt.apply();
    assert.equal(
      git("diff", "--name-only").trim(),
      "demo/src/agent360_src/agents/prompts/analyst.md",
    );
    const path = base + "studio.bindings.json";
    writeFileSync(path, readFileSync(path, "utf8") + "\n");
    assert.throws(() => request("tool/double"));
  },
);
suite(
  "compiled GTM owners, deterministic review, typed edits and blocked operations",
  (t) => {
    const { actor, base, git, request, review } = project(t);
    const { entries } = actor.sources;
    const status = request("", "status");
    for (const [key, d] of Object.entries(entries)) {
      if (!d.files.length) {
        assert.ok(d.read_only);
        assert.throws(() => request(key));
        continue;
      }
      assert.ok(status.paths[key], key);
      for (const file of d.files) {
        assert.equal(
          createHash("sha256")
            .update(readFileSync(base + file.path))
            .digest("hex"),
          file.digest,
        );
      }
    }
    const edit =
      (next) =>
      ([file]) => ({ edits: [{ id: file.id, next: next(file.text) }] });
    const kinds = new Set();
    for (const [key, d] of Object.entries(entries)) {
      if (
        !["rust", "markdown", "json"].includes(d.writer) ||
        kinds.has(key.split("/")[0])
      )
        continue;
      if (status.blocked[key]) {
        assert.ok(d.files.some((file) =>
          file.owners.some((owner) => entries[owner].read_only)), key);
        assert.throws(() => review(key, edit((text) => text + "// blocked\n")));
        continue;
      }
      kinds.add(key.split("/")[0]);
      const r = review(
        key,
        edit((text) =>
          d.writer === "json"
            ? json({ gtm: 7, hr: 8 })
            : text + (d.writer === "rust" ? "// reviewed\n" : "reviewed\n"),
        ),
      );
      assert.equal(r.diff.length, 1);
      assert.equal(r.diff[0].path, "demo/" + d.files[0].path);
      assert.deepEqual(r.diff[0].owners.sort(), d.files[0].owners.sort());
    }
    const pair = 'agent-tool/["gtm","qualify_lead"]',
      surface = 'binding/["gtm","web"]';
    function json(v) {
      return JSON.stringify(v, null, 2) + "\n";
    }
    for (const key of [pair, surface]) {
      const plan = review(
        key,
        edit(() => json({ [key]: { enabled: false } })),
      );
      assert.equal(
        plan.diff[0].path,
        "demo/src/agent360_src/settings/studio.json",
      );
      assert.throws(() =>
        review(
          key,
          edit(() => json({ 'binding/["hr","web"]': { enabled: false } })),
        ),
      );
    }
    assert.throws(() =>
      review(
        "model/gtm",
        edit(() => json({ "model/gtm": { model: "foreign" } })),
      ),
    );
    const model =
      entries["configuration/defaults"].schema.properties["model/gtm"];
    model.schema.properties.model.enum.push("approved");
    review(
      "model/gtm",
      edit(() => json({ "model/gtm": { model: "approved" } })),
    );
    const restore = review("restore/gtm", ([settings, prompt]) => ({
      edits: [
        { id: settings.id, next: json({ [pair]: { enabled: false } }) },
        { id: prompt.id, next: "Restored instructions\n" },
      ],
    }));
    assert.equal(restore.diff.length, 2);
    const storage = review(
      "storage/primary",
      edit((s) => s.replace("seconds: 900", "seconds: 600")),
    );
    assert.equal(storage.diff.length, 1);
    const schema = review(
      "table/leads",
      edit((s) => s.replace("pub company:", "pub company_name:")),
    );
    assert.equal(schema.diff.length, 1);
    assert.equal(schema.diff[0].path, "demo/src/agent360_src/tables/leads.rs");
    assert.throws(() =>
      review(
        "agent/gtm",
        edit(() => null),
      ),
    );
    assert.throws(() => request("unregistered/work"));
    assert.equal(git("status", "--porcelain"), "");
    actor.keys = actor.keys.filter((k) => k !== "agent/hr");
    assert.throws(() => request(pair));
    assert.throws(() => restore.apply());
    assert.equal(git("status", "--porcelain"), "");
  },
);
suite(
  "trigger changes require explicit wiring, exact owner access and an unused path",
  (t) => {
    const { actor, base, git, request, review } = project(t, true);
    const plan = (op) => review(registry, () => ({ operation: op }));
    const add = {
      action: "create",
      kind: "webhook",
      workflow: "lead-audit",
      id: "test-hook",
    };
    assert.throws(() => plan({ ...add, workflow: "missing" }));
    assert.throws(() => plan({ ...add, id: "user-message" }));
    assert.throws(() => plan({ ...add, id: "../../invalid" }));
    assert.throws(() =>
      plan({ ...add, kind: "cron", expression: "99 0 0 * * *" }),
    );
    assert.equal(
      plan({ ...add, action: "update", id: "gtm-webhook" }).diff.length,
      1,
    );
    const retire = { action: "retire", id: "lead-import" };
    assert.equal(plan(retire).diff.length, 3);
    const rename = { ...retire, action: "rename", nextId: "audit-input" };
    assert.equal(plan(rename).diff.length, 4);
    const refs = actor.sources.entries["workflow/lead-audit"].dependencies;
    refs.push("trigger/lead-import");
    assert.throws(() => plan(rename));
    refs.pop();
    const all = actor.keys;
    actor.keys = all.filter((k) => k !== "workflow/lead-audit");
    assert.throws(() => plan(add));
    actor.keys = all;
    const creation = plan(add);
    assert.equal(creation.diff.length, 3);
    assert.equal(git("status", "--porcelain"), "");
    creation.apply();
    const file = base + "src/agent360_src/triggers/test-hook.json";
    assert.equal(JSON.parse(readFileSync(file, "utf8")).kind, "webhook");
    assert.match(
      git("status", "--porcelain", "--untracked-files=all"),
      /\?\? .*test-hook.json/,
    );
    assert.throws(() => plan(add));
  },
);
suite(
  "an independent new file or stale mapping invalidates the whole review",
  (t) => {
    const { base, request, review, git } = project(t, true);
    const plan = review(registry, () => ({
      operation: {
        action: "create",
        kind: "cron",
        expression: "0 0 9 * * *",
        id: "morning",
        workflow: "capacity-plan",
      },
    }));
    const file = base + "src/agent360_src/triggers/morning.json";
    writeFileSync(file, "outside\n");
    assert.throws(() => plan.apply());
    assert.equal(readFileSync(file, "utf8"), "outside\n");
    const stale = request(registry);
    assert.notEqual(stale.base, stale.draft.base);
    request(registry, "discard", {
      base: stale.base,
      revision: stale.draft.revision,
    });
    assert.equal(request(registry).draft, undefined);
    assert.equal(git("diff", "--name-only"), "");
    const index = base + "studio.bindings.json";
    writeFileSync(index, readFileSync(index, "utf8") + "\n");
    assert.throws(() => request("prompt/gtm"));
  },
);

suite(
  "an additional SDK resource writer is discoverable and its shared owner can veto changes",
  (t) => {
    const { actor, base, review, request } = project(t);
    const index = base + "studio.bindings.json",
      map = JSON.parse(readFileSync(index, "utf8"));
    const path = "src/agent360_src/skills/inspect.json";
    mkdirSync(base + "src/agent360_src/skills");
    writeFileSync(base + path, "{}\\n");
    const sha = (file) =>
      createHash("sha256").update(readFileSync(file)).digest("hex");
    const file = { path, digest: sha(base + path), owners: [] };
    function add(key, writer) {
      const read_only = writer ? null : "No approved writer";
      map.components[key] = [path];
      map.resources[key] = { version: 1, writer, read_only };
      writeFileSync(index, JSON.stringify(map));
      actor.sources.index_digest = sha(index);
      actor.keys.push(key);
      file.owners.push(key);
      actor.sources.entries[key] = {
        version: 1,
        files: [file],
        writer,
        read_only,
        schema: null,
        dependencies: [],
        registered: false,
      };
    }
    const proposal = ([file]) => ({
      edits: [{ id: file.id, next: JSON.stringify({ name: "inspect" }) }],
    });
    add("skill/inspect", "json");
    assert.equal(review("skill/inspect", proposal).diff.length, 1);
    add("sandbox/inspect", null);
    assert.ok(request("", "status").blocked["skill/inspect"]);
    assert.throws(() => review("skill/inspect", proposal));
    actor.keys.pop();
    assert.throws(() => request("skill/inspect"));
  },
);

suite(
  "apply one authorized shared step, prompt or assignment per fresh checkout",
  (t) => {
    for (const key of [
      'step/["demo-follow-up","internal-draft"]',
      "prompt/gtm",
      'agent-tool/["gtm","qualify_lead"]',
    ]) {
      const { actor, review, git } = project(t);
      const file = actor.sources.entries[key].files[0];
      const step = key.startsWith("step/");
      if (step)
        assert.ok(
          file.owners.some((k) => k.includes("lead-intake")),
          file.path,
        );
      const change = () =>
        review(key, ([f]) => ({
          edits: [
            {
              id: f.id,
              next: step
                ? f.text + "// shared review\n"
                : key.startsWith("prompt/")
                  ? f.text + "Synthetic change.\n"
                  : JSON.stringify({ [key]: { enabled: false } }, null, 2) +
                    "\n",
            },
          ],
        }));
      const plan = change();
      assert.equal(plan.diff.length, 1);
      assert.equal(plan.diff[0].path, "demo/" + file.path);
      if (step) {
        const all = actor.keys;
        actor.keys = all.filter((k) => !k.includes("lead-intake"));
        assert.throws(() => plan.apply());
        assert.equal(git("diff", "--name-only"), "");
        actor.keys = all;
        change().apply();
      } else plan.apply();
      assert.equal(git("diff", "--name-only").trim(), "demo/" + file.path);
    }
  },
);

suite(
  "workspace review scopes storage policy edits, tickets and drafts to one project",
  (t) => {
    const { root, base, git, request, review, actor, writer } = project(t);
    const manifest = root + "/agent360.workspace.toml";
    const toml =
      "version=1\n" +
      ["gtm", "coding"]
        .map(
          (id, i) =>
            '[[projects]]\nid="' +
            id +
            '"\nroot="' +
            (i ? "coding" : "demo") +
            '"\napplication="' +
            actor.application +
            '"\n',
        )
        .join("");
    writeFileSync(manifest, toml);
    cpSync(base, root + "/coding", { recursive: true });
    git("add", ".");
    git(
      "-c",
      "user.name=Test",
      "-c",
      "user.email=test@example.invalid",
      "commit",
      "-qm",
      "workspace",
    );
    writer.bindings = ["gtm", "coding"].map((project, i) => ({
      ...writer.bindings[0],
      project,
      workspace: true,
      directory: i ? "coding" : "demo",
    }));
    const select = (project) =>
      Object.assign(actor, {
        project,
        directory: project === "gtm" ? "demo" : "coding",
        revision: createHash("sha256").update(toml).digest("hex"),
        session: project,
      });
    const key = "storage/primary";
    const change = ([file]) => ({
      edits: [
        {
          id: file.id,
          next: file.text.replace("seconds: 900", "seconds: 720"),
        },
      ],
    });
    select("gtm");
    const old = review(key, change);
    select("coding");
    assert.equal(request(key).draft, undefined);
    const plan = review(key, change);
    assert.throws(() => old.apply());
    assert.deepEqual(
      plan.diff.map((d) => d.path),
      ["coding/src/agent360_src/storage/primary.rs"],
    );
    writeFileSync(manifest, toml + "# stale\n");
    assert.throws(() => plan.apply());
    writeFileSync(manifest, toml);
    const fresh = review(key, change);
    fresh.apply();
    assert.equal(
      git("diff", "--name-only").trim(),
      "coding/src/agent360_src/storage/primary.rs",
    );
    select("gtm");
    assert.ok(request(key).draft);
    actor.directory = "coding";
    assert.throws(() => request(key));
  },
);

suite("inline routes change exactly one compiled destination with an explicit permit", (t)=>{
  const key='route/["daily-capacity",null]';
  const denied=project(t);
  assert.ok(denied.request(key).context.blocked[key]);
  const permit={"daily-capacity":["lead-audit","missing","hr-flow"]};
  const prompt=project(t,false,permit,"prompt");
  assert.throws(()=>prompt.request(key));
  const reviewer=project(t,false,permit,"reviewer");
  assert.equal(reviewer.request(key).context.writable,false);
  const {actor,request,review,base,git}=project(t,false,permit);
  const {context,files:[file]}=request(key);
  assert.ok(context.blocked["application/"+actor.application]);
  assert.deepEqual(context.pairs[key].choices,{"lead-audit":"lead_audit"});
  const edit=(text)=>()=>({edits:[{id:file.id,next:text}]});
  const next=file.text.replace("daily_capacity => capacity_plan","daily_capacity => lead_audit");
  assert.throws(()=>review(key,edit(next+"// unrelated\n")));
  assert.throws(()=>review(key,edit(next.replace("daily_capacity => lead_audit","daily_capacity => discount_review"))));
  const changed=review(key,edit(next));
  const absolute=base+"src/agent360_src/project.rs";
  writeFileSync(absolute,file.text+"// concurrent edit\n");
  assert.throws(changed.apply);
  writeFileSync(absolute,file.text);
  const revoked=review(key,edit(next));
  permit["daily-capacity"]=[];
  assert.throws(revoked.apply);
  permit["daily-capacity"]=["lead-audit"];
  const approved=review(key,edit(next));
  assert.equal(approved.diff.length,1);
  approved.apply();
  assert.equal(readFileSync(absolute,"utf8"),next);
  assert.equal(git("diff","--name-only").trim(),"demo/src/agent360_src/project.rs");
  assert.ok(request(key).context.blocked[key]);
});

suite(
  "agent and triggered workflow creation reviews exactly one unstaged change",
  (t) => {
    const { actor, base, request, git } = project(t);
    const key = "studio/create";
    const status = request(key, "status");
    assert.equal(status.createRust, true);
    const config = {
      base: status.identity,
      creation: {
        kind: "route",
        trigger: "schedule",
        time: "07:30",
        id: "daily",
        workflow: "pipeline",
        destination: "steps",
        steps: [
          {kind:"format",template:"Summarize {{input}}"},
          {kind:"new-agent"},
          {kind:"project",id:"internal-draft"},
          {kind:"approval",reviewer:"demo-owner"},
        ],
        agent: {
          id: "reporter",
          name: "Reporter",
          instructions: "Summarize the event",
          tools: ["qualify_lead"],
          model: "flash-lite",
        },
      },
    };
    const review = request(key, "review", config);
    assert.equal(review.diff.length, 5);
    const workflow = review.diff.find((file) => file.path.endsWith("/pipeline.rs"));
    assert.match(workflow.next, /format-1[\s\S]*reporter[\s\S]*internal-draft[\s\S]*demo-owner/);
    assert.equal(git("status", "--porcelain"), "");
    assert.throws(() => request(key, "apply", config));
    assert.throws(() =>
      request(
        key,
        "apply",
        { ...config, creation: { ...config.creation, time: "08:15" } },
        review.ticket,
      ),
    );
    const { ticket } = request(key, "review", config);
    request(key, "apply", config, ticket);
    assert.equal(git("diff", "--cached"), "");
    for (const f of review.diff)
      assert.equal(readFileSync(base + f.path.slice(5), "utf8"), f.next);
    assert.match(git("diff"), /triggered_workflow\(daily => pipeline\)/);
    assert.throws(() => request(key, "apply", config, ticket));
    assert.equal(actor.generation, 1);
  },
);

suite(
  "source creation rejects role, missing owners, secret, stale project and collision",
  (t) => {
    const { actor, base, request, writer } = project(t);
    const key = "studio/create";
    const config = {
      base: request(key, "status").identity,
      creation: {
        kind: "agent",
        agent: {
          id: "writer",
          name: "Writer",
          instructions: "Write a summary",
          model: "flash-lite",
          tools: [],
        },
      },
    };
    const review = () => request(key, "review", config);
    const { ticket } = review();
    writer.bindings[0].role = "prompt";
    assert.throws(review);
    writer.bindings[0].role = "author";
    const keys = actor.keys;
    actor.keys = keys.filter((k) => k !== "agent/hr");
    assert.throws(review);
    actor.keys = keys;
    config.creation.agent.model = "flash";
    assert.throws(review);
    config.creation.agent.model = "flash-lite";
    config.creation.agent.instructions = "password=abc";
    assert.throws(review);
    config.creation.agent.instructions = "Write a summary";
    const path = base + "src/agent360_src/agents/writer.rs";
    writeFileSync(path, "from another editor");
    assert.throws(() => request(key, "apply", config, ticket));
    assert.equal(readFileSync(path, "utf8"), "from another editor");
    rmSync(path);
    const file = base + "src/agent360_src/project.rs";
    writeFileSync(file, readFileSync(file, "utf8") + "\n// concurrent edit\n");
    assert.throws(() => request(key, "apply", config, ticket));
  },
);

generated("first trigger creates its directory only on apply", (t) => {
  const { base, request } = project(t);
  const key = "studio/create";
  const config = {
    base: request(key, "status").identity,
    creation: {
      kind: "route",
      trigger: "webhook",
      id: "new-request",
      workflow: "answer-request",
      destination: "call",
      agentId: "reader",
    },
  };
  const { ticket } = request(key, "review", config);
  const path = base + "src/agent360_src/triggers/new_request.rs";
  assert.throws(() => readFileSync(path));
  request(key, "apply", config, ticket);
  assert.match(readFileSync(path, "utf8"), /WebhookAccess::VerifiedCaller/);
});

suite("creator review pins every selected message surface and preserves other agents", (t) => {
  const { base, git, request } = project(t, false, undefined, "creator");
  const key = "studio/create";
  const config = {
    base: request(key, "status").identity,
    creation: {
      kind: "route",
      trigger: "message",
      channel: ["web", "slack"],
      workflow: "reporter-inbox",
      destination: "steps",
      steps: [
        { kind: "new-agent" },
        { kind: "format", template: "Report · {{input}}" },
      ],
      agent: {
        id: "reporter",
        name: "Reporter",
        instructions: "Summarize the request",
        model: "flash-lite",
        tools: [],
      },
    },
  };
  const changes = (channel) => ({
    ...config,
    creation: { ...config.creation, channel },
  });
  assert.throws(() => request(key, "review", changes(["web", "absent"])));
  const { ticket, diff } = request(key, "review", config);
  assert.equal(diff.length, 4);
  const agent = diff.find((file) => file.path.endsWith("/agents/reporter.rs"));
  assert.ok(agent.next.includes('.channels(["web", "slack"])'));
  assert.ok(agent.next.includes('.on_message("reporter-inbox")'));
  assert.throws(() => request(key, "apply", changes(["web"]), ticket));
  assert.equal(git("status", "--porcelain"), "");
  request(key, "apply", config, request(key, "review", config).ticket);
  assert.equal(readFileSync(base + "src/agent360_src/agents/reporter.rs", "utf8"), agent.next);
  assert.equal(git("diff", "--name-only").trim(), "demo/src/agent360_src/project.rs");
  assert.equal(git("diff", "--cached"), "");
});

suite("creator can add an agent only on the selected branch and cannot edit existing code", (t) => {
  const { actor, request, git } = project(t, false, undefined, "creator");
  const key = "studio/create";
  const status = request(key, "status");
  assert.equal(status.createRust, true);
  assert.ok(request("prompt/gtm").files.length);
  assert.ok(Object.keys(status.paths).every((name) => name.startsWith("prompt/")));
  for (const name of ["agent/gtm", "application/" + actor.application, 'route/["daily-capacity",null]']) {
    assert.throws(() => request(name));
    assert.throws(() => request(name, "save", { base: status.identity, edits: [] }));
  }
  const config = {
    base: status.identity,
    creation: {
      kind: "agent",
      agent: {
        id: "reporter",
        name: "Reporter",
        instructions: "Summarize the event",
        tools: [],
        model: "flash-lite",
      },
    },
  };
  const preview = () => request(key, "review", config);
  assert.throws(() => request(key, "review", { ...config, edits: [] }));
  const { ticket, diff } = preview();
  assert.equal(diff.length, 3);
  assert.equal(git("status", "--porcelain"), "");
  git("switch", "-qc", "elsewhere");
  assert.equal(request(key, "status").createRust, false);
  assert.throws(() => request(key, "apply", config, ticket));
  assert.equal(git("status", "--porcelain"), "");
  git("switch", "-q", "feature");
  actor.author = false;
  assert.throws(preview);
  actor.author = true;
  request(key, "apply", config, preview().ticket);
  assert.match(git("diff"), /reporter/);
  assert.equal(git("diff", "--cached"), "");
});
