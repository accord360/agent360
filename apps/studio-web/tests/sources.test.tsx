import { expect, test } from "bun:test";
import { execFileSync } from "node:child_process";
import {
  mkdtempSync,
  realpathSync,
  mkdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { randomBytes } from "node:crypto";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { renderToStaticMarkup } from "react-dom/server";
import { SourceInventory } from "../src/components/project/SourceInventory";
import { establish, invoke, sourceAction } from "./migration/sources.server";

test("a missing resolver never accepts a browser path", async () => {
  const original = process.env.AGENT360_SOURCE_HOST;
  try {
    delete process.env.AGENT360_SOURCE_HOST;
    expect(
      (await invoke({ action: "repositories", instance: "/tmp/private" })).data
        .error,
    ).toBe("disabled");
  } finally {
    if (original !== undefined) process.env.AGENT360_SOURCE_HOST = original;
  }
});
const cli = process.env.AGENT360_TEST_CLI;
const fixture = process.env.AGENT360_TEST_SOURCE_FIXTURE;
test.skipIf(!cli || !fixture)(
  "one Studio gateway and CLI resolve all five providers at the same commit",
  async () => {
    const root = realpathSync(mkdtempSync(join(tmpdir(), "source-check-")));
    const repo = join(root, "repo");
    const env = { ...process.env };
    try {
      const files = JSON.parse(
        execFileSync(fixture!, ["fixture"], { encoding: "utf8" }),
      );
      for (const [path, value] of Object.entries(files)) {
        const f = join(repo, path);
        mkdirSync(dirname(f), { recursive: true });
        writeFileSync(f, Buffer.from(value as number[]));
      }
      const git = (...args: string[]) =>
        execFileSync(
          "git",
          [
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            ...args,
          ],
          { cwd: repo, encoding: "utf8" },
        ).trim();
      git("init", "-q", "-b", "main");
      git("add", ".");
      git("commit", "-q", "-m", "fixture");
      const commit = git("rev-parse", "HEAD"),
        access = randomBytes(32).toString("hex");
      Object.assign(process.env, {
        AGENT360_SOURCE_HOST: fixture,
        AGENT360_SOURCE_PROVIDER_FIXTURE: root,
        AGENT360_SOURCE_PROVIDER_PIN: commit,
        AGENT360_SOURCE_SECRET: access,
        AGENT360_SOURCE_ACCESS: access,
      });
      const run = (...args: string[]) =>
        JSON.parse(
          execFileSync(cli!, ["sources", ...args], {
            encoding: "utf8",
            env: { ...process.env },
          }),
        );
      expect((await establish("x".repeat(36))).data.error).toBe("denied");
      const login = await establish(
        access,
        undefined,
        undefined,
        undefined,
        "external",
      );
      const id = login.session;
      expect(id).toBeTruthy();
      expect(login.data.installations).toEqual(run("list").installations);
      expect(login.data.installations?.length).toBe(5);
      const inventory = new Set<string>();
      for (const { instance } of login.data.installations!) {
        const repos = (await invoke({ action: "repositories", instance }, id))
          .data.repositories!;
        expect(repos).toEqual(run("repositories", instance).repositories);
        const locator = repos[0].locator;
        const refs = (await invoke({ action: "refs", instance, locator }, id))
          .data.refs!;
        expect(refs).toEqual(run("refs", instance, locator).refs);
        const target = { instance, locator, branch: "main", commit };
        const projects = (await invoke({ action: "projects", target }, id)).data
          .projects!;
        expect(projects).toEqual(
          run("projects", instance, locator, "main", commit).projects,
        );
        expect(projects.map((p) => p.id)).toEqual(["coding", "gtm"]);
        for (const project of ["coding", "gtm"]) {
          const data = (await invoke({ action: "open", target, project }, id))
            .data;
          expect(data.error).toBeUndefined();
          const view = data.view!;
          expect(view).toEqual(
            run("open", instance, locator, "main", commit, project).view,
          );
          expect(view.verified || view.local_apply || view.remote_review).toBe(
            false,
          );
          expect(view.binding.revision.commit).toBe(commit);
          const html = renderToStaticMarkup(<SourceInventory view={view} />);
          expect(html).toContain("Unverified source");
          expect(html).not.toContain(access);
          expect(html).not.toContain(root);
          if (project === "gtm") {
            inventory.add(JSON.stringify([view.components, view.files]));
            for (const key of [
              "table/leads",
              "table/lead_qualifications",
              "workspace/lead-reports",
              "sandbox/report-builder",
            ])
              expect(html).toContain(key);
          } else expect(html).not.toContain("table/leads");
        }
      }
      expect(inventory.size).toBe(1);
      expect(git("rev-parse", "HEAD")).toBe(commit);
      expect(git("status", "--porcelain")).toBe("");
      const stale = invoke({ action: "status" }, id);
      await invoke({ action: "disconnect" }, id);
      expect((await stale).data.error).toBe("stale");
      expect((await invoke({ action: "status" }, id)).data.error).toBe(
        "expired",
      );
      expect(
        (await invoke({ action: "publish" } as never, id)).data.error,
      ).toBe("invalid");
      const config = join(root, "config.json");
      const localId = execFileSync(cli!, ["sources", "identify"], {
        encoding: "utf8",
        env: { ...process.env, AGENT360_LOCAL_CHECKOUT: repo },
      }).trim();
      const identity = {
        tenant: "org",
        principal: "dev",
        instance: "dev",
        installation: "machine",
        expires_ms: Date.now() + 120000,
        repositories: [{ id: localId, locator: "my-checkout" }],
      };
      writeFileSync(
        config,
        JSON.stringify({
          tenant: "org",
          principal: "dev",
          state: join(root, "state.sqlite"),
          installations: [
            {
              grant: identity,
              adapter: { provider: "local", root: repo },
              projects: [
                {
                  repository: localId,
                  project: {
                    root: "apps/gtm",
                    id: "gtm",
                    application: "gtm-agents-demo",
                  },
                },
              ],
            },
          ],
        }),
      );
      process.env.AGENT360_SOURCE_CONFIG = config;
      process.env.AGENT360_SOURCE_HOST = cli;
      process.env.AGENT360_SOURCE_APPROVAL_DIR = root;
      expect(git("remote")).toBe("");
      const start = await sourceAction({ action: "local" });
      expect(start.data.approval).toBeTruthy();
      writeFileSync(join(root, start.data.approval!), "", { flag: "wx" });
      const real = await sourceAction(
        { action: "approve" },
        undefined,
        start.attempt,
      );
      expect(
        (await sourceAction({ action: "approve" }, undefined, start.attempt))
          .data.error,
      ).toBe("approval_expired");
      expect(real.session).toBeTruthy();
      const local = {
        instance: "dev",
        locator: "my-checkout",
        branch: "main",
        commit,
      };
      const result = await invoke(
        { action: "projects", target: local },
        real.session,
      );
      expect(result.data.projects?.map((p) => p.id)).toEqual(["gtm"]);
      const selected = await invoke(
        { action: "open", target: local, project: "gtm" },
        real.session,
      );
      expect(selected.data.view).toEqual(
        run("open", "dev", "my-checkout", "main", commit, "gtm").view,
      );
      expect(JSON.stringify(selected.data)).not.toContain(root);
      await invoke({ action: "disconnect" }, real.session);
      expect(git("status", "--porcelain")).toBe("");
    } finally {
      for (const k of Object.keys(process.env))
        if (k.startsWith("AGENT360_SOURCE_")) delete process.env[k];
      Object.assign(process.env, env);
      rmSync(root, { recursive: true, force: true });
    }
  },
  60000,
);
import {
  RevisionSummary,
  ReviewDiff,
} from "../src/components/project/GitReview";

test("review revisions and source changes are shown independently and escaped", () => {
  const proposed = "a".repeat(40),
    merged = "b".repeat(40),
    deployed = "c".repeat(40);
  const html = renderToStaticMarkup(
    <RevisionSummary
      deployed={deployed}
      record={{
        head: proposed,
        id: "123",
        branch: "branch",
        base: "d".repeat(40),
        remote: { id: "42", head: proposed, state: "merged", merged },
      }}
    />,
  );
  for (const s of [
    "Proposed",
    proposed,
    "Merged",
    merged,
    "Deployed",
    deployed,
  ])
    expect(html).toContain(s);
  const diff = renderToStaticMarkup(
    <ReviewDiff
      plan={{
        owners: ["sandbox/report-builder"],
        affected: ["workflow/report"],
        impacts: ["Security review"],
        files: [
          { path: "sandbox.rs", before: "old", after: "<script>test</script>" },
        ],
      }}
    />,
  );
  for (const s of [
    "sandbox.rs",
    "Security review",
    "workflow/report",
    "&lt;script&gt;",
  ])
    expect(diff).toContain(s);
  expect(diff).not.toContain("<script>");
});

test.skipIf(!fixture)(
  "review gateway requires confirmation and updates history through the isolated SDK host",
  async () => {
    const root = realpathSync(mkdtempSync(join(tmpdir(), "studio-review-")));
    const env = { ...process.env };
    const access = randomBytes(32).toString("hex");
    const commit = "a".repeat(40);
    try {
      Object.assign(process.env, {
        AGENT360_SOURCE_HOST: fixture,
        AGENT360_SOURCE_SECRET: access,
        AGENT360_SOURCE_PROVIDER_FIXTURE: root,
        AGENT360_SOURCE_PROVIDER_PIN: commit,
        AGENT360_SOURCE_PROVIDER_REVIEW_FIXTURE: "yes",
      });
      const session = (
        await establish(access, undefined, undefined, undefined, "external")
      ).session;
      const { data } = await invoke(
        {
          action: "open",
          project: "gtm",
          target: {
            instance: "git",
            locator: "org/mono",
            branch: "main",
            commit,
          },
        },
        session,
      );
      expect(data.error).toBeUndefined();
      const ticket = data.reviewTicket!;
      expect(ticket).toBeTruthy();
      const html = renderToStaticMarkup(
        <SourceInventory view={data.view!} ticket={ticket} />,
      );
      expect(html).toContain("Propose a Git change");
      expect(html).not.toContain(ticket);
      const send = async (
        operation: import("../src/api/sources").ReviewOperation,
      ) =>
        (await invoke({ action: "review", operation, ticket }, session)).data;
      const path = "src/agent360_src/agents/prompts/sample.md",
        after = "New instructions";
      expect(
        (await send({ kind: "read", path })).review?.plan?.files[0].before,
      ).toBe("Sample instructions");
      const preview = await send({ kind: "preview", path, after });
      expect(preview.review?.plan?.files[0].after).toEqual(after);
      expect((await send({ kind: "history" })).review?.history).toEqual([]);
      const submit = {
        kind: "submit" as const,
        path,
        after,
        confirmation: preview.review!.confirmation!,
      };
      expect((await send({ ...submit, after: "changed" })).error).toBe("stale");
      const receipt = await send(submit);
      expect(receipt.review?.remote?.id).toBe("135");
      expect((await send(submit)).review).toEqual(receipt.review);
      const log = await send({ kind: "history" });
      expect(log.review?.history).toHaveLength(1);
      expect(JSON.stringify(log)).not.toContain(after);
      expect(JSON.stringify(log)).not.toContain(access);
      await invoke({ action: "refresh" }, session);
      expect((await send(submit)).error).toBe("stale");
      await invoke({ action: "disconnect" }, session);
    } finally {
      for (const k of Object.keys(process.env))
        if (k.startsWith("AGENT360_SOURCE_")) delete process.env[k];
      Object.assign(process.env, env);
      rmSync(root, { recursive: true, force: true });
    }
  },
  30000,
);

test("technical inventory bookmark keeps its source identity and filter", async () => {
  const { studioSearch } = await import("../src/navigation");
  const selected = {
    component: "memory-policy/gtm-memory",
    kind: "memory-policy",
    q: "gtm",
    section: "components",
  };
  expect(studioSearch(selected)).toEqual(selected);
});
