import { expect, test } from "bun:test";
import { createHash } from "node:crypto";
import {
  mkdtempSync,
  mkdirSync,
  realpathSync,
  writeFileSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execute } from "./migration/gateway.server";
const digest = (s: string) => createHash("sha256").update(s).digest("hex");
test.skipIf(!process.env.AGENT360_TEST_CLI)(
  "SDK inventory gates Studio selection, switching, DB publication and stale mappings",
  async () => {
    const root = realpathSync(mkdtempSync(join(tmpdir(), "a360-studio-")));
    const env = { ...process.env };
    const grants = ["gtm", "coding", "private"].map((id) => ({
      id,
      root: "apps/" + id,
      application: id + "-demo",
    }));
    const manifest = join(root, "agent360.workspace.toml");
    const toml =
      "version = 1\n" +
      grants
        .map(
          (p) =>
            "[[projects]]\n" +
            Object.entries(p)
              .map(([k, v]) => k + " = " + JSON.stringify(v))
              .join("\n"),
        )
        .join("\n");
    writeFileSync(manifest, toml);
    const servers = grants
      .slice(0, 2)
      .map(({ id, root: folder, application }) => {
        const key = "application/" + application;
        const path = "src/agent360_src/project.rs";
        mkdirSync(join(root, folder, "src/agent360_src"), { recursive: true });
        const index = JSON.stringify({
          version: 2,
          project: application,
          components: { [key]: [path] },
        });
        writeFileSync(join(root, folder, "studio.bindings.json"), index);
        writeFileSync(join(root, folder, path), application);
        return Bun.serve({
          hostname: "127.0.0.1",
          port: 0,
          fetch(req) {
            if (req.headers.get("authorization") !== "Bearer " + id)
              return new Response(null, { status: 401 });
            const route = new URL(req.url).pathname.split("/").pop();
            if (route === "application")
              return Response.json({
                application,
                workspace: {
                  tenant: "local",
                  environment: "development",
                  project: id,
                },
                generation: 1,
                sources: {
                  version: 2,
                  project: application,
                  index_digest: digest(index),
                  entries: {
                    [key]: { files: [{ path, digest: digest(application) }] },
                  },
                },
              });
            if (route === "capabilities")
              return Response.json({
                version: "v1",
                read: true,
                edit: true,
                publish: true,
              });
            if (route === "components")
              return Response.json({ components: [], generation: 1, total: 0 });
            return new Response(null, { status: 404 });
          },
        });
      });
    const settings = {
      AGENT360_WORKSPACE_ROOT: root,
      AGENT360_PROJECT_BINDINGS: JSON.stringify(grants.slice(0, 2)),
      AGENT360_WORKSPACE_CLI: process.env.AGENT360_TEST_CLI!,
      AGENT360_STUDIO_CONNECTIONS: JSON.stringify({
        gtm: servers[0].url.origin,
        coding: servers[1].url.origin,
      }),
    };
    try {
      Object.assign(process.env, settings);
      const list = await execute({ action: "connections" });
      expect(list.status).toBe(200);
      expect(JSON.parse(list.json!).map((p: { key: string }) => p.key)).toEqual(
        ["coding", "gtm"],
      );
      for (const key of [undefined, "private"])
        expect(
          (await execute({ action: "connect", key, token: "gtm" })).status,
        ).toBe(403);
      const first = await execute({
        action: "connect",
        key: "gtm",
        token: "gtm",
      });
      expect(first.status).toBe(200);
      expect((await execute({ action: "publish" }, first.session)).status).toBe(
        403,
      );
      const second = await execute(
        { action: "connect", key: "coding", token: "coding" },
        first.session,
      );
      expect(second.status).toBe(200);
      expect((await execute({ action: "catalog" }, first.session)).status).toBe(
        401,
      );
      const view = JSON.parse(
        (await execute({ action: "catalog" }, second.session)).json!,
      );
      expect(view.app.application).toBe("coding-demo");
      expect(view.rights.publish).toBe(false);
      writeFileSync(manifest, toml + "\n# new revision");
      expect(
        (await execute({ action: "catalog" }, second.session)).status,
      ).toBe(409);
      expect(
        (await execute({ action: "catalog" }, second.session)).status,
      ).toBe(401);
      writeFileSync(
        join(root, "apps/coding/src/agent360_src/project.rs"),
        "stale build",
      );
      expect(
        (await execute({ action: "connect", key: "coding", token: "coding" }))
          .status,
      ).toBe(409);
    } finally {
      for (const server of servers) server.stop(true);
      for (const k of Object.keys(settings))
        if (env[k] === undefined) delete process.env[k];
        else process.env[k] = env[k];
      rmSync(root, { recursive: true });
    }
  },
  15000,
);
