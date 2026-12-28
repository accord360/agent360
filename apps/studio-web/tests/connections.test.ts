import { expect, test } from "bun:test";
import { execute } from "./migration/gateway.server";

test("offline and limited connections isolate sessions, stale replies and source writes", async () => {
  const env = { ...process.env };
  const gate = Promise.withResolvers<void>(),
    started = Promise.withResolvers<void>();
  const serve = (name: string) =>
    Bun.serve({
      hostname: "127.0.0.1",
      port: 0,
      async fetch(req) {
        if (req.headers.get("authorization") !== "Bearer " + name)
          return new Response(null, { status: 401 });
        const path = new URL(req.url).pathname;
        if (path.endsWith("capabilities"))
          return Response.json({
            version: name === "unsupported" ? "v0" : "v1",
            read: true,
            edit: false,
            managed: false,
            source_sync: true,
          });
        if (path.endsWith("application"))
          return Response.json({
            application: name,
            workspace: {
              tenant: "local",
              project: "default",
              environment: "development",
            },
            generation: 1,
          });
        if (path.endsWith("components"))
          return Response.json({ components: [], total: 0, generation: 1 });
        if (path.endsWith("trace")) {
          started.resolve();
          await gate.promise;
          return Response.json({ private: true });
        }
        return new Response(null, { status: 403 });
      },
    });
  const local = serve("local"),
    remote = serve("remote"),
    old = serve("unsupported");
  try {
    process.env.AGENT360_SERVER = local.url.origin;
    process.env.AGENT360_STUDIO_LABEL = "GTM Agents";
    process.env.AGENT360_STUDIO_CONNECTIONS = JSON.stringify({
      remote: remote.url.origin,
      old: old.url.origin,
      unsafe: "http://example.org",
    });
    const choices = JSON.parse(
      (await execute({ action: "connections" })).json!,
    );
    expect(choices[0].name).toBe("GTM Agents");
    expect(choices[1].name).toContain("remote");
    expect(choices.map((c: { key: string }) => c.key)).toEqual([
      "default",
      "remote",
      "old",
    ]);
    expect(
      (await execute({ action: "connect", key: "unsafe", token: "local" }))
        .status,
    ).toBe(403);
    expect(
      (await execute({ action: "connect", key: "old", token: "unsupported" }))
        .status,
    ).toBe(422);
    const first = await execute({ action: "connect", token: "local" });
    expect(
      JSON.parse((await execute({ action: "catalog" }, first.session)).json!)
        .app.application,
    ).toBe("local");
    const pending = execute({ action: "trace", id: "test" }, first.session);
    await started.promise;
    const second = await execute(
      { action: "connect", token: "remote", key: "remote" },
      first.session,
    );
    gate.resolve();
    expect((await pending).status).toBe(409);
    expect((await execute({ action: "catalog" }, first.session)).status).toBe(
      401,
    );
    const catalog = JSON.parse(
      (await execute({ action: "catalog" }, second.session)).json!,
    );
    expect(catalog.app.application).toBe("remote");
    expect(catalog.rights.source_sync).toBe(false);
    expect(
      (
        await execute(
          { action: "sync-preview", key: "agent/demo" },
          second.session,
        )
      ).status,
    ).toBe(403);
  } finally {
    gate.resolve();
    for (const server of [local, remote, old]) server.stop(true);
    for (const key of ["AGENT360_SERVER", "AGENT360_STUDIO_CONNECTIONS", "AGENT360_STUDIO_LABEL"])
      if (env[key] === undefined) delete process.env[key];
      else process.env[key] = env[key];
  }
});
