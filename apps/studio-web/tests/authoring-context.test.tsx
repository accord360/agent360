import { expect, test } from "bun:test";
import {
  createMemoryHistory,
  RouterContextProvider,
} from "@tanstack/react-router";
import { renderToStaticMarkup } from "react-dom/server";
import { getRouter } from "../src/router";
import {
  AuthoringContext,
  RetiredWorkflow,
} from "../src/components/composition/AuthoringContext";
const key = 'route/["daily-capacity",null]';
const trigger = "trigger/daily-capacity",
  flow = "workflow/capacity-plan";
const entries: any = {
  [key]: { pair: { workflow: "capacity-plan" } },
  [trigger]: {},
  [flow]: {},
  "agent/gtm": {
    dependencies: ["memory-policy/history"],
    memory_access: {
      memory: "history",
      origin: "AgentMemory",
      allowed_by_policy: ["recall"],
      authority_available: true,
    },
  },
  "memory-policy/history": {
    schema: {
      properties: {
        history: { const: 8 },
        memory_tools: {
          const: {
            memory: "history",
            source: "AgentMemory",
            tools: ["recall", "store"],
            private: "private-fact",
          },
        },
      },
    },
  },
  "tool/qualify_lead": {},
};
const props: any = {
  items: [
    { key, trigger, destination: flow, kind: "route" },
    { key: trigger },
    { key: flow },
  ],
  detail: {
    component: { id: "gtm" },
    destinations: [{ attached: true, name: "web", enabled: true }],
  },
  app: {
    sources: {
      entries,
      replacements: { "workflow/qualify-lead": "tool/qualify_lead" },
    },
  },
  rights: {
    read: true,
    full_catalog: true,
    checkout: { paths: { [trigger]: ["a"], [flow]: ["b"], [key]: ["p"] } },
  },
  tab: "Settings",
};
async function html(node: React.ReactNode) {
  const router = getRouter();
  router.update({
    history: createMemoryHistory({ initialEntries: ["/workflows"] }),
  });
  await router.load();
  return renderToStaticMarkup(
    <RouterContextProvider router={router}>{node}</RouterContextProvider>,
  );
}
test("both endpoints open one protected pair and separate owners", async () => {
  for (const selected of [key, trigger, flow]) {
    const out = await html(<AuthoringContext {...props} selected={selected} />);
    expect(out).toContain("Review destination");
    expect(out).toContain(encodeURIComponent(key));
    expect(out).toContain("Trigger settings");
    expect(out).toContain("Workflow logic");
    expect(out).toContain("Account access");
  }
  expect(
    await html(
      <AuthoringContext
        {...props}
        selected={trigger}
        items={props.items.slice(0, 2)}
      />,
    ),
  ).toBe("");
});
test("permissions restrict memory information and never expose facts", async () => {
  const view = (full: boolean) =>
    html(
      <AuthoringContext
        {...props}
        rights={{ read: true, full_catalog: full }}
        selected="agent/gtm"
      />,
    );
  expect(await view(false)).toBe("");
  const out = await view(true);
  for (const text of [
    "8 messages",
    "Recall",
    "Store",
    "Blocked by tool policy",
    "Requires permission",
    "Web",
  ])
    expect(out).toContain(text);
  expect(out).not.toContain("private-fact");
});
test("historical mapping is explicit and cannot offer an invocation", async () => {
  const out = await html(
    <RetiredWorkflow {...props} requested="workflow/qualify-lead" />,
  );
  expect(out).toContain("Retired workflow");
  expect(out).toContain("View replacement tool");
  expect(out).not.toContain("Run workflow");
  expect(
    await html(
      <RetiredWorkflow
        {...props}
        requested="workflow/qualify-lead"
        rights={{ read: true }}
      />,
    ),
  ).not.toContain("qualify_lead");
});
test("separate agent and reply placements show approval and effect", async () => {
  const graph = {
    nodes: [
      {
        key: "one",
        targets: ["agent/gtm"],
        effect: "Reconcile",
        approval: true,
      },
      { key: "two", targets: [], reply: true, approval: false },
    ],
  };
  const out = await html(
    <AuthoringContext {...props} selected={flow} detail={{ graph }} />,
  );
  for (const text of ["Call Agent", "Reply", "Reconcile", "Approval required"])
    expect(out).toContain(text);
});
