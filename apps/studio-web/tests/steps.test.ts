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
