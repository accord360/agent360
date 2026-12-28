import { expect, test } from "bun:test";
import {
  choose,
  placementChoices,
  placementProblem,
  type Assignment,
  type RouteInfo,
  type Entry,
} from "../src/api/composition";
import { execute } from "./migration/gateway.server";

const entry = (key: string): Entry => ({
  key,
  definition: {
    description: "Qualify",
    version: "v1",
    input: {
      type: "object",
      required: ["company"],
      properties: { company: { type: "string" } },
    },
    output: "bool",
    effects: [],
  },
});
test("pick only reusable logic, check required fields, aliases and locked schemas", () => {
  const qualification = entry("tool/qualify_lead");
  const rows = [
    qualification,
    entry("agent/owner"),
    entry("route/private"),
    entry("trigger-preset/slack"),
    entry("skill/notes"),
    entry("model/default"),
  ];
  expect(placementChoices(rows, "agent/owner", "qualification")).toEqual([
    qualification,
  ]);
  expect(
    placementChoices([qualification], "workflow/lead-intake", "qualification"),
  ).toEqual([qualification]);
  const mapping = JSON.stringify({ company: "$.name" });
  expect(placementProblem(qualification, "check", mapping, "")).toBe("");
  for (const invalid of [
    "{}",
    '{"company":"eval()"}',
    '{"company":"$","principal":"$"}',
  ])
    expect(placementProblem(qualification, "check", invalid, "")).toBeTruthy();
  expect(placementProblem(qualification, "check", mapping, "{}")).toContain(
    "fixed",
  );
  expect(
    placementProblem(
      entry("agent/ask"),
      "first",
      mapping,
      '{"type":"object","properties":{"answer":{"type":"string"}}}',
    ),
  ).toBe("");
  expect(
    placementProblem(entry("agent/ask"), "second", mapping, "{}"),
  ).toBeTruthy();
});
test("reject malformed result requirements and inherited input keys", () => {
  const e = entry("agent/ask");
  const invalid = JSON.stringify({
    type: "object",
    properties: { a: { type: "integer" } },
    required: ["b"],
  });
  expect(placementProblem(e, "check", '{"company":"$"}', invalid)).toContain(
    "typed",
  );
  e.definition.input = {
    type: "object",
    properties: { constructor: { type: "string" } },
    required: ["constructor"],
  };
  expect(placementProblem(e, "check", "{}", "")).toContain("constructor");
});
test("path overrides and exceptions are local and immutable", () => {
  const a = {
    key: "one",
    path: ["customer", "lookup"],
    service: "connected-app/company",
    eligible: ["approved"],
  } as Assignment;
  const r = {
    access: [a],
    policy: { mode: "user", roots: {}, shared: {}, selections: [] },
  } as RouteInfo;
  expect(choose(r, a, "approved").shared).toEqual({ one: "approved" });
  expect(r.policy!.shared).toEqual({});
  expect(() => choose(r, a, "somebody")).toThrow();
  expect(() => choose(r, a, "parent")).toThrow();
  r.policy!.mode = { system: { principal: "scheduler" } };
  r.policy!.roots[a.service] = "primary";
  const override = choose(r, a, "approved");
  expect(override.selections[0]).toEqual({
    path: a.path,
    target: a.service,
    choice: { slot: "approved" },
  });
  expect(
    choose({ ...r, policy: override }, a, "root").selections[0].choice,
  ).toBe("root");
  expect(choose({ ...r, policy: override }, a, "parent").selections).toEqual(
    [],
  );
  expect(() => choose(r, a, "personal")).toThrow();
});
test("fixed paths, encoded cursors, server permission and revoked session", async () => {
  const prev = process.env.AGENT360_SERVER;
  const seen: string[] = [];
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(req) {
      const u = new URL(req.url);
      seen.push(u.pathname);
      if (u.pathname.endsWith("/capabilities"))
        return Response.json({ version: "v1", read: true, edit: false });
      if (u.pathname.endsWith("/definitions"))
        return Response.json({
          cursor: u.searchParams.get("cursor"),
          key: u.searchParams.get("key"),
        });
      return Response.json({ services: [], routes: [], assign: false });
    },
  });
  try {
    process.env.AGENT360_SERVER = server.url.origin;
    const viewer = await execute({ action: "connect", token: "fixture" });
    const session = viewer.session!;
    expect(session).toBeTruthy();
    const key = "workflow/inspect&cursor=fake";
    expect(
      JSON.parse(
        (
          await execute(
            { action: "definitions", key, config: { cursor: "abc/1" } },
            session,
          )
        ).json!,
      ),
    ).toEqual({ key, cursor: "abc/1" });
    expect(
      (
        await execute(
          { action: "service-preview", config: { proposed: {} } },
          session,
        )
      ).status,
    ).toBe(403);
    expect(seen).not.toContain("/v1/admin/services");
    expect((await execute({ action: "services" }, session)).status).toBe(200);
    await execute({ action: "disconnect" }, session);
    expect((await execute({ action: "services" }, session)).status).toBe(401);
  } finally {
    if (prev === undefined) delete process.env.AGENT360_SERVER;
    else process.env.AGENT360_SERVER = prev;
    server.stop(true);
  }
});
