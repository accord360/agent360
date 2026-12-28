import { execute } from "./migration/gateway.server";
import { expect, test } from "bun:test";
import { controlPlane, type Project, type Deployment } from "../src/managed";
import type { Component } from "../src/api";

test("empty managed project through release, inspection, failed deploy and rollback", async () => {
  const scope = { tenant: "org", project: "test", environment: "production" };
  const project: Project = {
    ...scope,
    applications: [],
    registry: {
      models: ["fixture"],
      tools: ["lookup"],
      bindings: ["web"],
      steps: ["normalize"],
    },
    grants: ["edit", "publish", "deploy", "inspect"],
  };
  const drafts: Component[] = [];
  const releases = new Map<number, Component[]>();
  const receipts = new Map<string, { body: string; result: unknown }>();
  let latest: Deployment | undefined, active: number | undefined;
  const runs: { run: string; revision: number }[] = [];
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(req) {
      const principal = req.headers.get("authorization");
      const deny = (status = 403) => new Response(null, { status });
      if (principal !== "Bearer owner" && principal !== "Bearer editor")
        return deny(401);
      const op = new URL(req.url).pathname.split("/").pop();
      if (op === "capabilities")
        return Response.json({
          version: "v1",
          managed: true,
          authoring: true,
          deployment: true,
        });
      if (op === "projects")
        return Response.json([
          {
            ...project,
            grants: principal === "Bearer owner" ? project.grants : ["edit"],
          },
        ]);
      const body = await req.text();
      const {
        tenant,
        project: id,
        environment,
        application,
        input,
        requestId,
      } = JSON.parse(body);
      if (
        tenant !== scope.tenant ||
        id !== scope.project ||
        environment !== scope.environment
      )
        return deny();
      if (
        principal !== "Bearer owner" &&
        !["create", "agent", "workflow", "preview"].includes(op!)
      )
        return deny();
      const key = principal + ":" + requestId;
      const prior = receipts.get(key);
      if (prior)
        return prior.body === body ? Response.json(prior.result) : deny(409);
      if (op !== "create" && !project.applications.includes(application))
        return deny(404);
      let result: unknown;
      switch (op) {
        case "create":
          if (project.applications.length) return deny(429);
          if (input.application !== application || !application)
            return deny(400);
          project.applications.push(application);
          result = project;
          break;
        case "agent":
        case "workflow": {
          if (!input.name || drafts.some((d) => d.id === input.name))
            return deny(409);
          if (
            op === "agent" &&
            (!input.prompt ||
              input.model !== "fixture" ||
              input.tools.some((t: string) => t !== "lookup") ||
              input.bindings.some((b: string) => b !== "web"))
          )
            return deny(400);
          if (
            op === "workflow" &&
            (!input.steps.length ||
              input.steps.some(
                (s: string) =>
                  s !== "normalize" &&
                  !drafts.some((d) => d.kind === "agent" && d.id === s),
              ))
          )
            return deny(400);
          const component = {
            kind: op,
            id: input.name,
            config: input,
            references: input.steps ?? input.tools,
            schema: { readOnly: false },
          };
          drafts.push(component);
          result = component;
          break;
        }
        case "preview":
          result = { revision: releases.size + 1, components: drafts };
          break;
        case "publish":
          if (input.revision !== releases.size + 1 || !drafts.length)
            return deny(409);
          releases.set(input.revision, structuredClone(drafts));
          result = { revision: input.revision };
          break;
        case "rollback":
        case "deploy":
          if (!releases.has(input.revision)) return deny(409);
          latest = { revision: input.revision, state: "pending" };
          result = latest;
          break;
        case "status":
          if (latest?.state === "pending") {
            latest.state = latest.revision === 3 ? "failed" : "active";
            if (latest.state === "active") {
              active = latest.revision;
              runs.push({ run: crypto.randomUUID(), revision: active });
            }
          }
          result = { active, latest };
          break;
        case "runs":
          result = runs;
          break;
        case "trace": {
          const run = runs.find((r) => r.run === input.run);
          if (!run) return deny(404);
          result = { ...run, spans: ["workflow", "agent"] };
          break;
        }
        default:
          return deny(404);
      }
      receipts.set(key, { body, result: structuredClone(result) });
      return Response.json(result);
    },
  });
  const original = process.env.AGENT360_SERVER;
  process.env.AGENT360_SERVER = server.url.origin;
  try {
    const sessions = new Map<string, string>();
    for (const token of ["owner", "editor"]) {
      const login = await execute({ action: "connect", token });
      expect(login.status).toBe(200);
      sessions.set(token, login.session!);
    }
    const client = (token: string) =>
      controlPlane(async (key, config) => {
        const response = await execute(
          key === "projects"
            ? { action: "catalog" }
            : {
                action: "managed",
                key,
                config: config as Record<string, unknown>,
              },
          sessions.get(token),
        );
        if (response.status !== 200) throw Error(String(response.status));
        const data = JSON.parse(response.json!);
        return key === "projects" ? data.projects : data;
      });
    expect(
      (
        await execute(
          { action: "managed", key: "projects/../application" },
          sessions.get("owner"),
        )
      ).status,
    ).toBe(403);
    const owner = client("owner");
    expect((await owner.discover())[0].applications).toEqual([]);
    const args = [scope, "demo"] as const;
    const create = () =>
      owner.request(...args, "create", { application: "demo" }, "once");
    expect(await create()).toEqual(await create());
    await expect(
      owner.request(scope, "extra", "create", { application: "extra" }),
    ).rejects.toThrow("429");
    const agent = {
      name: "sales",
      prompt: "Help",
      model: "fixture",
      tools: ["lookup"],
      bindings: ["web"],
    };
    await owner.request(...args, "agent", agent);
    await expect(
      owner.request(...args, "workflow", { name: "bad", steps: ["unknown"] }),
    ).rejects.toThrow("400");
    await owner.request(...args, "workflow", {
      name: "intake",
      steps: ["normalize", "sales"],
    });
    for (const revision of [1, 2, 3]) {
      if (revision > 1)
        await owner.request(...args, "agent", {
          ...agent,
          name: "extra" + revision,
        });
      const preview = await owner.request(...args, "preview", {});
      expect(preview.revision).toBe(revision);
      await owner.request(...args, "publish", { revision });
      await expect(
        client("editor").request(...args, "deploy", { revision }),
      ).rejects.toThrow("403");
      const deploy = () =>
        owner.request(...args, "deploy", { revision }, "deploy" + revision);
      expect((await deploy()).state).toBe("pending");
      const status = await owner.request(...args, "status", {});
      expect(status.latest?.state).toBe(revision === 3 ? "failed" : "active");
      expect(status.active).toBe(Math.min(2, revision));
      await deploy();
    }
    await owner.request(...args, "rollback", { revision: 1 });
    expect((await owner.request(...args, "status", {})).active).toBe(1);
    const history = await owner.request(...args, "runs", {});
    expect(history.map((r) => r.revision)).toEqual([1, 2, 1]);
    const run = history[1].run;
    expect((await owner.request(...args, "trace", { run })).revision).toBe(2);
    await expect(
      owner.request({ ...scope, tenant: "other" }, "demo", "trace", { run }),
    ).rejects.toThrow("403");
  } finally {
    if (original === undefined) delete process.env.AGENT360_SERVER;
    else process.env.AGENT360_SERVER = original;
    server.stop(true);
  }
});
