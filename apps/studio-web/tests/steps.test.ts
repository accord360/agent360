import { expect, test } from "bun:test";
import { stepLibrary, usages } from "../src/stepLibrary";
function registration(
  flow: string,
  node: string,
  definition?: string,
  version = "1",
) {
  const id = JSON.stringify([flow, node]);
  return { id, key: "step/" + id, kind: "step", definition, version };
}
test("only explicit definition versions group, preserving node-specific usage", () => {
  const a = registration("a", "review", "check");
  const b = registration("b", "verify", "check");
  const list = [
    a,
    b,
    registration("c", "review", "check", "2"),
    registration("d", "review"),
    registration("e", "review"),
  ];
  expect(stepLibrary(list)).toHaveLength(4);
  expect(usages(list, b.id)).toEqual([a, b]);
  expect(usages([b], b.id)).toEqual([b]);
  expect(stepLibrary(list)[0].caption).toContain("a · b");
});

test("SDK identity includes origin and version and supports old catalogs", () => {
  const sdk = { ...registration("a", "Reply", "sdk.reply"), origin: "sdk" };
  const local = registration("b", "Reply", "sdk.reply");
  const def = {
    kind: "builtin",
    key: "builtin/sdk.reply",
    id: "sdk.reply",
    builtin: {
      id: "sdk.reply",
      version: "1",
      available: true,
      name: "Reply",
      audience: "Private",
      input: "Content",
      output: "Reply",
      modes: ["auto"],
    },
  };
  expect(stepLibrary([sdk, local, def]).map((i) => i.key)).toEqual([
    local.key,
    def.key,
  ]);
  const flows = ["gtm-flow", "hr-flow"];
  const rows = stepLibrary([
    def,
    ...flows.flatMap((flow) => [
      { ...registration(flow, "reply", "sdk.reply"), origin: "sdk" },
      registration(flow, "generate-response", "Generate Response"),
    ]),
  ]);
  expect(rows.map((r) => r.name)).toEqual(["Generate Response", "Reply"]);
  for (const row of rows) expect(row.caption).toContain("gtm-flow · hr-flow");
  expect(stepLibrary([def, def])).toHaveLength(1);
  expect(usages([sdk, local], sdk.id)).toEqual([sdk]);
  expect(stepLibrary([sdk])).toHaveLength(1);
  expect(stepLibrary([{ ...sdk, version: "2" }, def])).toHaveLength(2);
});

import { workflowViews } from "../src/navigation";
test("step definitions remain discoverable in Workflows", () => {
  expect(workflowViews.find((v) => v.title === "Steps")?.path).toBe("/steps");
  const a = registration("a", "check", "shared"),
    b = registration("b", "check", "shared", "2");
  expect(stepLibrary([a, b])).toHaveLength(2);
});
