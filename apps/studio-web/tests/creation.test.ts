import { expect, test } from "bun:test";
import { creationInventory, generate, root, slug, wire, type Creation } from "../src/api/creation";

const inventory = {
  "agent/hr": root + "agents/hr.rs",
  "workflow/lead-audit": root + "workflows/lead_audit.rs",
  "model-choice/flash-lite": root + "model_profiles/flash_lite.rs",
  "tool/qualify_lead": root + "tools/qualify_lead.rs",
  "surface/web": root + "channels/web.rs",
  "surface/slack": root + "channels/slack.rs",
};
const agent = {
  id: "sales-assistant",
  name: 'Sales "Assistant"',
  model: "flash-lite",
  instructions: "Answer customer questions.\n",
  tools: ["qualify_lead"],
};
const schedule: Extract<Creation, { kind: "route" }> = {
  kind: "route",
  trigger: "schedule",
  id: "morning",
  time: "09:05",
  workflow: "daily-update",
  channel: "web",
  destination: "inline",
  agent,
  agentId: "hr",
};
const base = `#[cfg(test)]
use super::fixtures::demo;
use super::workflows::lead_audit::lead_audit;
fn inventory(){
    agent360_sdk::project! { "sales";
        step(builtins::CALL_AGENT);
        workflow(lead_audit);
    }
}
`;

test("standalone agent uses project paths, quoted text, profile and tool references", () => {
  expect(slug("Sales Assistant")).toBe(agent.id);
  const plan = generate({ kind: "agent", agent }, inventory);
  expect(plan.modules[root + "agents/prompts/sales_assistant.md"]).toBe(
    agent.instructions,
  );
  const code = plan.modules[root + "agents/sales_assistant.rs"];
  expect(code).toContain(JSON.stringify(agent.name));
  expect(code).not.toContain(".channels(");
  expect(code).not.toContain(".on_message(");
  expect(code).toContain('.model_profile("flash-lite")');
  expect(code).toContain("qualify_lead::attachment()");
  expect(plan.declarations).toEqual(["agent(sales_assistant);"]);
  expect(wire(base, plan)).toStartWith(
    "#[cfg(test)]\nuse super::fixtures::demo;\nuse super::agents::sales_assistant::sales_assistant;",
  );
});

test("scheduled creation connects all new definitions and preserves the existing inventory", () => {
  const plan = generate(schedule, inventory);
  const code = wire(base, plan);
  expect(code.match(/CALL_AGENT/g)).toHaveLength(1);
  expect(code).toContain("triggered_workflow(morning => daily_update);");
  expect(code).toContain("workflow(lead_audit);");
  expect(plan.modules[root + "triggers/morning.rs"]).toContain('"0 5 9 * * *"');
  expect(plan.modules[root + "workflows/daily_update.rs"]).toContain(
    'call_agent::<String, String>("sales-assistant")',
  );
  expect(wire(base.replaceAll("\n", "\r\n"), plan)).toBe(
    code.replaceAll("\n", "\r\n"),
  );
  expect(() => wire(base + base, plan)).toThrow();
  expect(() => wire(code, plan)).toThrow();
});

test("verified webhook can reuse a workflow or call an existing agent", () => {
  const webhook = { ...schedule, trigger: "webhook" as const };
  const plan = generate(
    { ...webhook, workflow: "lead-audit", destination: "existing" },
    inventory,
  );
  expect(Object.keys(plan.modules)).toHaveLength(1);
  expect(plan.modules[root + "triggers/morning.rs"]).toContain(
    "WebhookAccess::VerifiedCaller",
  );
  expect(wire(base, plan)).toContain(
    "triggered_workflow(morning => lead_audit);",
  );
  const newFlow = generate({ ...webhook, destination: "call" }, inventory);
  expect(newFlow.modules[root + "workflows/daily_update.rs"]).toContain(
    'call_agent::<String, String>("hr")',
  );
  expect(newFlow.modules[root + "agents/hr.rs"]).toBeUndefined();
});

test("message routing belongs to the agent, with an explicit Reply step", () => {
  const plan = generate({ ...schedule, trigger: "message" }, inventory);
  expect(plan.modules[root + "agents/sales_assistant.rs"]).toContain(
    '.channels(["web"])',
  );
  expect(plan.modules[root + "agents/sales_assistant.rs"]).toContain(
    '.on_message("daily-update")',
  );
  expect(plan.modules[root + "workflows/daily_update.rs"]).toContain(
    'ctx.reply()?.text("reply")',
  );
  expect(wire(base, plan)).not.toContain("triggered_workflow(");
});

test("Web and Slack share a single reviewed agent, message workflow and reply", () => {
  const create = (channel: string[]) =>
    generate({ ...schedule, trigger: "message", channel }, inventory);
  const plan = create(["web", "slack"]);
  const code = plan.modules[root + "agents/sales_assistant.rs"];
  expect(code).toContain('.channels(["web", "slack"])');
  expect(code.match(/\.on_message\(/g)).toHaveLength(1);
  expect(plan.modules[root + "workflows/daily_update.rs"].match(/ctx\.reply\(/g))
    .toHaveLength(1);
  expect(create(["slack"]).modules[root + "agents/sales_assistant.rs"])
    .toContain('.channels(["slack"])');
  for (const ids of [[], ["web", "web"], ["web", "missing"], ["slack", 'evil")']])
    expect(() => create(ids)).toThrow();
});

test("unregistered surface declarations cannot become creation options", () => {
  const entry = (registered: boolean) => ({
    registered, version: 2, writer: "rust" as const, read_only: null, schema: null,
    files: [], dependencies: [],
  });
  const options = creationInventory({
    "surface/web": entry(true), "surface/slack": entry(false),
  });
  expect(Object.keys(options)).toEqual(["surface/web"]);
  expect(() => generate({
    ...schedule, trigger: "message", channel: ["web", "slack"],
  }, options)).toThrow();
});

test("reject invalid symbols, ambiguous paths, stale selections and invalid inputs", () => {
  for (const id of [
    "../file",
    "mod",
    "9name",
    "a;",
    "a b",
    "hr",
    "gen",
    "daily-update",
    "a".repeat(64),
  ]) {
    expect(() =>
      generate({ ...schedule, agent: { ...agent, id } }, inventory),
    ).toThrow();
  }
  for (const change of [
    { time: "25:00" },
    { workflow: "lead-audit" },
    { agent: { ...agent, model: "unavailable" } },
    { agent: { ...agent, tools: ["unknown"] } },
    { trigger: "message" as const, channel: "absent" },
  ]) {
    expect(() => generate({ ...schedule, ...change }, inventory)).toThrow();
  }
});

test("a trigger passes its field through ordered, distinct and approved step placements", () => {
  const steps = [
    { kind: "field", pointer: "/lead/name" },
    { kind: "format", template: 'Summarize "{{input}}"\nfor the owner' },
    { kind: "agent", id: "hr" },
    { kind: "new-agent" },
    { kind: "project", id: "internal-draft" },
    { kind: "approval", reviewer: "demo-owner" },
  ] as const;
  const input = {
    ...schedule,
    trigger: "webhook" as const,
    destination: "steps" as const,
    steps: [...steps],
  };
  const names = {
    ...inventory,
    "step-definition/internal-draft": root + "steps/internal_draft.rs",
  };
  const plan = generate(input, names);
  const code = plan.modules[root + "workflows/daily_update.rs"];
  expect(code).not.toContain("event-text");
  for (const marker of ["START", "END"]) {
    const declaration = "step(agent360_sdk::builtins::" + marker + ");";
    expect(plan.declarations).toContain(declaration);
    const existing = base.replace("step(builtins::CALL_AGENT);", declaration);
    expect(wire(existing, plan).split(declaration)).toHaveLength(2);
  }
  const parts = [
    ".start(agent360_sdk::builtins::START)",
    'pointer("/lead/name")',
    "format-2",
    'call_agent::<String, String>("hr")',
    'call_agent_at::<String, String>("call-agent-4", "sales-assistant")',
    'step("internal-draft")',
    'review_if(true, "demo-owner")',
    ".end(agent360_sdk::builtins::END)",
  ];
  let position = -1;
  for (const text of parts) {
    const next = code.indexOf(text);
    expect(next).toBeGreaterThan(position);
    position = next;
  }
  expect(() => generate(input, inventory)).toThrow();
  expect(
    plan.declarations.filter((line) => line.includes("CALL_AGENT")),
  ).toHaveLength(1);
  expect(wire(base, plan)).toContain(
    "triggered_workflow(morning => daily_update);",
  );
});

test("event types and step parameters are validated before review", () => {
  const create = (
    steps: import("../src/api/creation").StepInput[],
    trigger: "message" | "schedule" = "schedule",
  ) =>
    generate({ ...schedule, trigger, destination: "steps", steps }, inventory);
  const agent = { kind: "new-agent" } as const;
  const format = { kind: "format", template: "check {{input}}" } as const;
  const field = { kind: "field", pointer: "/field" } as const;
  for (const invalid of [
    [],
    [agent, agent],
    [format, field],
    [{ ...format, template: "missing" }],
    [{ ...field, pointer: "/bad~2" }],
    [{ kind: "approval" as const, reviewer: 'x"' }],
    [{ kind: "agent" as const, id: "missing" }],
    Array(17).fill(format),
  ]) {
    expect(() => create(invalid)).toThrow();
  }
  expect(() => create([field, agent], "message")).toThrow();
  expect(() => create([format], "message")).toThrow();
  const chat = create([agent, format], "message").modules[
    root + "workflows/daily_update.rs"
  ];
  expect(chat.indexOf("ctx.reply")).toBeGreaterThan(chat.indexOf("format-2"));
  const plain = create([format]);
  expect(plain.declarations.some((line) => line.includes("CALL_AGENT"))).toBe(
    false,
  );
  expect(plain.modules[root + "workflows/daily_update.rs"]).toContain(
    "event-text",
  );
});
