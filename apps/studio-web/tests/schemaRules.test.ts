import { expect, test } from "bun:test";
import { schemaIssue } from "../src/schemaRules";
test("type-specific rules and nested arrays", () => {
  const row = {
    type: "object",
    properties: {
      seats: { type: "integer", minimum: 1, maximum: 100 },
      company: { type: "string", minLength: 1 },
    },
    required: ["company"],
    additionalProperties: false,
  };
  expect(schemaIssue({ type: "array", items: row, minItems: 1 })).toBe("");
  expect(
    schemaIssue({
      type: "array",
      items: {
        ...row,
        properties: { seats: { type: "integer", minimum: 70, maximum: 3 } },
      },
    }),
  ).toContain("items.seats");
});
test("invalid schema constraints are blocked before review", () => {
  for (const s of [
    { type: "string", pattern: "." },
    { type: "object", properties: { key: { $ref: "other" } } },
    { type: "array", minItems: -1 },
    { type: "string", enum: ["a", "a"] },
    { type: "integer", exclusiveMinimum: 2, maximum: 2 },
    { type: "string", minLength: 1.1 },
    { type: "object", required: [1] },
    { type: "typo" },
  ])
    expect(schemaIssue(s)).toBeTruthy();
});
