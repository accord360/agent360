import { expect, test } from "bun:test";
import { operator } from "./migration/operator.server";
test("operator preserves scope, gap, cancellation and denial without replay", async () => {
  let calls = 0;
  const page = await operator(
    async (req) => {
      calls++;
      expect(req.command.kind).toBe("observe");
      return Response.json({
        version: 1,
        run: req.run,
        status: "running",
        observation: {
          kind: "history_gap",
          earliest: 45,
          cursor: { run: "r", application: "a", sequence: 300 },
          status: "running",
        },
      });
    },
    "r",
    { kind: "observe", after: { run: "r", application: "a", sequence: 1 } },
  );
  expect(page.observation?.kind).toBe("history_gap");
  expect(calls).toBe(1);
  expect(
    (
      await operator(
        async () =>
          Response.json({
            version: 1,
            run: "r",
            status: "cancelled",
            observation: null,
          }),
        "r",
        { kind: "cancel", key: "a" },
      )
    ).status,
  ).toBe("cancelled");
  await expect(
    operator(async () => Response.json("denied", { status: 403 }), "r", {
      kind: "inspect",
    }),
  ).rejects.toThrow("denied");
});
