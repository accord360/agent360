import { test, expect } from "bun:test";
import { readFileSync } from "node:fs";
import cases from "../../studio-api/tests/contract.json";
import { api, watchTest, type Command } from "../src/api";

test("Axum operations and browser wire formats agree", async () => {
  const source = readFileSync(
    new URL("../src/api/index.ts", import.meta.url),
    "utf8",
  );
  const commands = source
    .split("export type Command = {")[1]
    .split("ticket?:")[0];
  expect(cases.map((c) => c.action).sort()).toEqual(
    [...commands.matchAll(/"([a-z-]+)"/g)].map((m) => m[1]).sort(),
  );
  const previous = globalThis.fetch;
  try {
    for (const { action, request, status } of cases) {
      globalThis.fetch = (async (url, init) => {
        expect(url).toBe("/api/studio/v1/" + action);
        expect(init?.method).toBe("POST");
        expect(init?.credentials).toBe("same-origin");
        expect(init?.redirect).toBe("error");
        expect(JSON.parse(String(init?.body))).toEqual(
          action === "test-stream" ? { config: request.config } : request,
        );
        return Response.json(
          status === 200
            ? { ok: true }
            : {
                error: "Access denied for this project.",
                request_id: "fixture",
              },
          { status },
        );
      }) as typeof fetch;
      if (action === "test-stream")
        expect((await watchTest({ data: request.config! })).ok).toBe(true);
      else if (status === 200)
        expect(await api({ action, ...request } as Command)).toEqual({
          ok: true,
        });
      else
        await expect(api({ action, ...request } as Command)).rejects.toThrow(
          "Access denied for this project.",
        );
    }
  } finally {
    globalThis.fetch = previous;
  }
});
