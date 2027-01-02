import { expect, test } from "bun:test";
import { assignment } from "../src/components/agents/AgentTools";
import type { Detail } from "../src/api";
test("tool assignments require the same generation, authorized pair and visible tool", () => {
  const id = JSON.stringify(["sales", "echo"]),
    key = "agent-tool/" + id;
  const agent: Detail = {
    generation: 4,
    component: {
      kind: "agent",
      id: "sales",
      config: {},
      schema: {},
      references: [key],
    },
  };
  const binding: Detail = {
    generation: 4,
    component: {
      kind: "agent-tool",
      id,
      config: { enabled: false },
      schema: {},
      references: ["tool/echo"],
    },
  };
  expect(assignment(agent, key, binding)).toEqual({
    key,
    name: "echo",
    enabled: false,
  });
  expect(
    assignment(agent, key, { ...binding, tool_description: " Echo input " })
      .description,
  ).toBe("Echo input");
  expect(
    assignment(agent, key, { ...binding, tool_description: null }).description,
  ).toBeUndefined();
  expect(() =>
    assignment(agent, key, {
      ...binding,
      tool_description: "Hidden",
      generation: 3,
    }),
  ).toThrow();
  expect(() =>
    assignment(agent, key, {
      ...binding,
      component: { ...binding.component, references: [] },
    }),
  ).toThrow();
  expect(() =>
    assignment(
      { ...agent, component: { ...agent.component, id: "hr" } },
      key,
      binding,
    ),
  ).toThrow();
});
