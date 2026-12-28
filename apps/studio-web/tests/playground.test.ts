import { expect, test } from "bun:test";
import { conversationRequest, readEvents } from "../src/api/playground";
import { execute } from "./migration/gateway.server";
import { studioSearch } from "../src/navigation";

test("old agent chat links open Playground without reusing a live thread", () => {
  expect(studioSearch({
    component: "agent/gtm", tab: "chat", thread: "live", turn: "old", side: "Draft",
  })).toEqual({ component: "agent/gtm", tab: "playground" });
});

test("chat and retries send only the configured model with no draft", () => {
  const turn = conversationRequest("hello", 0);
  expect(turn.mode).toBe("published");
  expect(turn.external).toBe(true);
  expect(turn).not.toHaveProperty("draft");
  const retry = conversationRequest(turn.text, 1, turn.event);
  expect(retry.event).not.toBe(turn.event);
  expect(retry.retry).toBe(turn.event);
  expect(retry.revision).toBe(1);
  expect(retry).not.toHaveProperty("draft");
});

test("reply bookmark keeps opaque selection and drops message content", () => {
  const ref = {
    component: "agent/gtm",
    tab: "playground",
    thread: "a",
    turn: "one",
    side: "Draft",
  };
  expect(
    studioSearch({ ...ref, instructions: "private", text: "secret" }),
  ).toEqual(ref);
});
test("chunked server frames preserve utf8 and stop at disconnect", async () => {
  const bytes = new TextEncoder().encode(
    'data: {"sequence":1,"stage":"✓"}\r\n\r\ndata: {"sequence":2}\n\n',
  );
  const ctl = new AbortController();
  const events: unknown[] = [];
  await readEvents(
    new ReadableStream({
      start(c) {
        for (const b of bytes) c.enqueue(Uint8Array.of(b));
        c.close();
      },
    }),
    (e) => {
      events.push(e);
      ctl.abort();
    },
    ctl.signal,
  );
  expect(events).toEqual([{ sequence: 1, stage: "✓" }]);
});
test("no old host fallback, no live proof or expired stream reaches dispatch", async () => {
  const old = process.env.AGENT360_SERVER;
  let posts = 0;
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(req) {
      if (req.method === "POST") posts++;
      if (req.url.endsWith("/capabilities"))
        return Response.json({ version: "v1" });
      return new Response(null, { status: 404 });
    },
  });
  try {
    process.env.AGENT360_SERVER = server.url.origin;
    const { session } = await execute({
      action: "connect",
      token: "offline-fixture",
    });
    expect(session).toBeTruthy();
    for (const action of [
      "playground",
      "message-action",
      "test-component",
    ] as const) {
      expect((await execute({ action }, session)).status).toBe(428);
      expect(
        (await execute({ action, ticket: "obsolete" }, session)).status,
      ).toBe(428);
    }
    expect(posts).toBe(0);
    await execute({ action: "disconnect" }, session);
    expect((await execute({ action: "test-stream" }, session)).status).toBe(
      401,
    );
  } finally {
    server.stop(true);
    if (old === undefined) delete process.env.AGENT360_SERVER;
    else process.env.AGENT360_SERVER = old;
  }
});

test("resume consumes snapshots once and ignores stale turns and duplicates", async () => {
  const { observe } = await import("../src/api/playground");
  const cursors: unknown[] = [];
  const seen: string[] = [];
  await observe(
    "agent",
    "private",
    "one",
    new AbortController().signal,
    (t) => seen.push(t.id),
    async ({ data }) => {
      cursors.push(data.cursor);
      const frame = (
        sequence: number,
        event: string,
        done = false,
        gap = false,
      ) =>
        "data: " +
        JSON.stringify({
          sequence,
          done,
          gap,
          snapshot: { id: "private", turns: [{ request: { event } }] },
        }) +
        "\n\n";
      return new Response(
        cursors.length === 1
          ? frame(1, "one") + frame(2, "other", true)
          : frame(1, "one") +
              frame(4, "one", true, true) +
              frame(4, "one", true),
      );
    },
  );
  expect(cursors).toEqual([0, 1]);
  expect(seen).toEqual(["private", "private"]);
});

test("lost grant clears observation without retrying a forbidden stream", async () => {
  const { observe, AccessLost } = await import("../src/api/playground");
  let attempts = 0;
  await expect(
    observe(
      "agent",
      "private",
      "one",
      new AbortController().signal,
      () => {
        throw Error("unexpected data");
      },
      async () => {
        attempts++;
        return new Response(null, { status: 403 });
      },
    ),
  ).rejects.toBeInstanceOf(AccessLost);
  expect(attempts).toBe(1);
});

test("disconnect revokes an open gateway reader before the next frame", async () => {
  const old = process.env.AGENT360_SERVER;
  let send!: ReadableStreamDefaultController<Uint8Array>;
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(req) {
      if (req.url.endsWith("/capabilities"))
        return Response.json({ version: "v1", agent_tests: true });
      if (!req.url.endsWith("/agent-tests/stream") || req.method !== "POST")
        return new Response(null, { status: 403 });
      return new Response(
        new ReadableStream({
          start(c) {
            send = c;
            c.enqueue(new TextEncoder().encode("first\n\n"));
          },
        }),
        { headers: { "Content-Type": "text/event-stream" } },
      );
    },
  });
  try {
    process.env.AGENT360_SERVER = server.url.origin;
    const { session } = await execute({
      action: "connect",
      token: "offline-fixture",
    });
    const r = await execute(
      { action: "test-stream", config: { cursor: 0 } },
      session,
    );
    const reader = r.stream!.body!.getReader();
    expect((await reader.read()).done).toBe(false);
    await execute({ action: "disconnect" }, session);
    send.enqueue(new TextEncoder().encode("forbidden\n\n"));
    send.close();
    await expect(reader.read()).rejects.toThrow();
  } finally {
    server.stop(true);
    if (old === undefined) delete process.env.AGENT360_SERVER;
    else process.env.AGENT360_SERVER = old;
  }
});
