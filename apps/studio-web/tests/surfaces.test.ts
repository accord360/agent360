import { expect, test } from "bun:test";
import { execute } from "./migration/gateway.server";

test("surface setup limits credential forwarding and redacts failures", async () => {
  const original = new Map(["AGENT360_SERVER", "AGENT360_STUDIO_CONNECTIONS", "AGENT360_PUBLIC_API"]
    .map((name) => [name, process.env[name]] as const));
  const requests: { path: string; body: Record<string, unknown> }[] = [];
  const secrets = { bot_token: "xoxb-private-fixture", secret: "private-signing-fixture" };
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(req) {
      if (req.headers.get("authorization") !== "Bearer offline-operator")
        return new Response(null, { status: 401 });
      const path = new URL(req.url).pathname;
      if (path === "/v1/admin/capabilities") return Response.json({ version: "v1" });
      if (req.method !== "POST") return new Response(null, { status: 404 });
      const body = await req.json() as Record<string, unknown>;
      requests.push({ path, body });
      if (body.action === "save")
        return Response.json({ error: "Agent schema " + secrets.secret }, { status: 422 });
      if (path.endsWith("/web")) return Response.json({ kind: "web", ready: true });
      return Response.json({
        kind: "slack", can_save: true, ...secrets,
        team: "T1", user: "U1", stage: "delivered", check_id: "sample",
        transport: "http", callback: "https://events.example.org/v1/slack/slack/agents/sales/events",
        prompt: "test message", manifest: { settings: { socket_mode_enabled: true } },
      });
    },
  });
  try {
    process.env.AGENT360_SERVER = server.url.origin;
    process.env.AGENT360_PUBLIC_API = "http://127.0.0.1:8000";
    process.env.AGENT360_STUDIO_CONNECTIONS = JSON.stringify({ secondary: server.url.origin });
    const login = (key: string) => execute({ action: "connect", token: "offline-operator", key });
    const local = (await login("default")).session;
    const other = (await login("secondary")).session;
    expect(local).toBeTruthy();
    expect(other).toBeTruthy();
    const send = (action: string, session = local, id = "slack") => execute({
      action: "agent-surface", key: "sales", id, base: 7,
      config: { action, ...secrets, mode: "socket", origin: "", check_id: "sample" },
    }, session);
    expect((await send("verify", other)).status).toBe(403);
    expect((await send("save", other)).status).toBe(403);
    expect((await send("invalid")).status).toBe(400);
    expect(requests).toHaveLength(0);
    expect(JSON.parse((await send("details", other)).json!).can_save).toBe(false);
    expect(requests[0]).toEqual({
      path: "/v1/admin/agents/sales/surfaces/slack", body: { action: "details", base: 7 },
    });
    const manifest = JSON.parse((await send("manifest")).json!);
    expect(manifest.manifest.settings.socket_mode_enabled).toBe(true);
    expect(requests.at(-1)?.body).not.toHaveProperty("secret");
    const verified = await send("verify");
    expect(requests.at(-1)?.body).toMatchObject(secrets);
    expect(JSON.parse(verified.json!)).toMatchObject({ team: "T1", user: "U1", can_save: true });
    expect(verified.json).not.toContain("private");
    const failed = await send("save");
    expect(failed.status).toBe(422);
    expect(JSON.stringify(failed)).not.toContain("private");
    expect(JSON.parse((await send("begin-dm")).json!)).toMatchObject({
      prompt: "test message", transport: "http",
      callback: "https://events.example.org/v1/slack/slack/agents/sales/events",
    });
    expect(JSON.parse((await send("watch-dm")).json!).stage).toBe("delivered");
    expect(requests.at(-1)?.body).toEqual({ action: "watch-dm", base: 7, check_id: "sample" });
    const web = JSON.parse((await send("test", local, "web")).json!);
    expect(web.endpoint).toBe("http://127.0.0.1:8000/v1/agents/sales/chat");
    expect(web.stream).toBe(web.endpoint + "/stream");
    for (const session of [local, other]) await execute({ action: "disconnect" }, session);
  } finally {
    server.stop(true);
    for (const [name, value] of original) {
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
  }
});
