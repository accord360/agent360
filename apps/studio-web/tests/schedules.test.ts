import { expect, test } from "bun:test";
import { execute } from "./migration/gateway.server";

test("schedule controls use the connected identity, page history and isolate pause", async () => {
  const saved = process.env.AGENT360_SERVER;
  const paused = new Map([["daily", false], ["hourly", false]]);
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const url = new URL(request.url);
      if (request.headers.get("authorization") !== "Bearer fixture")
        return new Response(null, { status: 401 });
      const path = url.pathname;
      if (path.endsWith("capabilities"))
        return Response.json({ version: "v1", read: true, edit: true });
      if (path.endsWith("application"))
        return Response.json({ application: "fixture", generation: 1 });
      if (path === "/v1/admin/schedules")
        return Response.json([...paused].map(([id, paused]) => ({ id, paused })));
      if (path === "/v1/admin/schedules/daily") {
        if (request.method === "POST") {
          paused.set("daily", (await request.json()).paused);
          return Response.json(null);
        }
        return Response.json({ offset: url.searchParams.get("offset") });
      }
      return new Response(null, { status: 403 });
    },
  });
  try {
    process.env.AGENT360_SERVER = server.url.origin;
    const { session } = await execute({action:"connect",token:"fixture"});
    expect(session).toBeTruthy();
    expect((await execute({action:"schedule-list"})).status).toBe(401);
    const pause = { action: "schedule-status", id: "daily", config: {paused: true} } as const;
    expect((await execute(pause, session)).status).toBe(200);
    expect((await execute({...pause, id:"hourly"}, session)).status).toBe(403);
    const list = await execute({action:"schedule-list"}, session);
    expect(JSON.parse(list.json!)).toEqual([{id:"daily",paused:true},{id:"hourly",paused:false}]);
    const page = await execute({action:"schedule-history",id:"daily",base:10},session);
    expect(JSON.parse(page.json!).offset).toBe("10");
    await execute({action:"disconnect"},session);
  } finally {
    server.stop(true);
    if (saved === undefined) delete process.env.AGENT360_SERVER;
    else process.env.AGENT360_SERVER = saved;
  }
});
