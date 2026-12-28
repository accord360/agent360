import { test, expect } from "bun:test";
import { execute } from "./migration/gateway.server";
import { localSource } from "./migration/checkout.server";

test("linked discovery fails closed without an authenticated, scoped development writer", async () => {
  const restore = { ...process.env };
  const app = {
    workspace: {
      tenant: "local",
      project: "default",
      environment: "development",
    },
    generation: 0,
    application: "sample",
    release: "dev",
  };
  const rights = {
    version: "v1",
    viewer: "test",
    linked: true,
    full_catalog: true,
    reviewed_deployment: false,
    source_author: true,
    read: true,
    edit: false,
    preview: false,
    publish: false,
    traces: false,
    execute: false,
    source_sync: false,
  };
  let posts = 0;
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(req) {
      const path = new URL(req.url).pathname;
      if (req.method === "POST") posts++;
      if (path.endsWith("/capabilities")) return Response.json(rights);
      if (path.endsWith("/deployment"))
        return Response.json({ operation: req.method });
      if (path.endsWith("/application")) return Response.json(app);
      if (path.endsWith("/components"))
        return Response.json({ components: [], generation: 0, total: 0 });
      return new Response(null, { status: 403 });
    },
  });
  try {
    process.env.AGENT360_SERVER = server.url.origin;
    process.env.AGENT360_SOURCE_PROJECT = app.application;
    delete process.env.AGENT360_LOCAL_WRITER;
    const { session } = await execute({ action: "connect", token: "fixture" });
    const data = JSON.parse(
      (await execute({ action: "catalog" }, session)).json!,
    );
    expect(data.rights.linked).toBe(true);
    expect(data.rights.publish).toBe(false);
    expect(data.rights.checkout).toBeUndefined();
    expect(
      (await execute({ action: "git-open", key: "prompt/gtm" }, session))
        .status,
    ).toBe(403);
    expect(
      (await execute({ action: "git-open", key: "prompt/gtm" })).status,
    ).toBe(401);
    process.env.AGENT360_LOCAL_WRITER = "1";
    expect(
      (await execute({ action: "publish", id: "stale" }, session)).status,
    ).toBe(403);
    expect(posts).toBe(0);
    const activate = () =>
      execute(
        {
          action: "release-activate",
          config: { ticket: "fixture", discard: [] },
        },
        session,
      );
    expect((await activate()).status).toBe(403);
    rights.reviewed_deployment = true;
    rights.full_catalog = false;
    expect((await activate()).status).toBe(403);
    rights.full_catalog = true;
    expect(
      JSON.parse((await execute({ action: "release-plan" }, session)).json!)
        .operation,
    ).toBe("GET");
    expect(JSON.parse((await activate()).json!).operation).toBe("POST");
    expect(posts).toBe(1);
    const read = (url: URL, grants = rights) =>
      localSource({ action: "git-status" }, session!, url, app, grants, []);
    await expect(
      read(new URL("https://example.invalid")),
    ).rejects.toMatchObject({ status: 403 });
    await expect(
      read(server.url, { ...rights, full_catalog: false }),
    ).rejects.toMatchObject({ status: 403 });
    app.workspace.tenant = "other";
    await expect(read(server.url)).rejects.toMatchObject({ status: 403 });
    app.workspace.tenant = "local";
    process.env.STUDIO_ORIGIN = "https://example.invalid";
    await expect(read(server.url)).rejects.toMatchObject({ status: 403 });
  } finally {
    server.stop(true);
    for (const name of [
      "AGENT360_SERVER",
      "AGENT360_SOURCE_PROJECT",
      "AGENT360_LOCAL_WRITER",
      "STUDIO_ORIGIN",
    ]) {
      if (restore[name] === undefined) delete process.env[name];
      else process.env[name] = restore[name];
    }
  }
});
