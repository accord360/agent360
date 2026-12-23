import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ControlEditor,
  controlIssue,
  type Settings,
} from "../src/components/workflows/ControlEditor";
import { stepLibrary } from "../src/stepLibrary";
function placement(control: Record<string, unknown>) {
  return {
    control,
    bounds: { limit: 3, concurrency: 2, retries: 1 },
    next: ["a", "b"],
    keys: ["pipeline", "renewals"],
  } as unknown as Settings;
}
function render(settings: Settings) {
  return renderToStaticMarkup(
    <ControlEditor settings={settings} disabled={false} change={() => {}} />,
  );
}
test("built-in controls appear once with placement usage", () => {
  const items = ["Conditional", "Switch", "Iterator", "Collect"].flatMap(
    (name) => {
      const id = "sdk." + name.toLowerCase();
      return [
        {
          kind: "builtin",
          key: "builtin/" + id,
          id,
          builtin: {
            id,
            version: "1",
            category: "control",
            name,
            input: "",
            output: "",
            modes: [],
            audience: "Workflow",
            available: true,
          },
        },
        {
          kind: "step",
          key: "step/" + id,
          id: JSON.stringify(["support", "route"]),
          origin: "sdk",
          definition: id,
          version: "1",
        },
      ];
    },
  );
  const list = stepLibrary(items);
  expect(list.length).toBe(4);
  expect(list.every((i) => i.caption?.includes("support"))).toBe(true);
});
test("predicate order, required fallback and keyboard move controls", () => {
  const c = {
    kind: "conditional",
    branches: [
      { predicate: "/x", target: "a" },
      { predicate: "/y", target: "b" },
    ],
    otherwise: "a",
  };
  const html = render(placement(c));
  expect(html).toContain("Move Else If 1 up");
  expect(html.indexOf("/x")).toBeLessThan(html.indexOf("/y"));
  expect(controlIssue(placement(c))).toBe("");
  for (const config of [
    { ...c, otherwise: "unknown" },
    { ...c, branches: [] },
    { ...c, branches: [{ target: "a", predicate: "/~x" }] },
  ])
    expect(controlIssue(placement(config))).toBeTruthy();
});
test("Switch requires unique exact typed cases and Default", () => {
  const c = {
    kind: "switch",
    selector: "/tier",
    scalar: "integer",
    cases: [{ value: 1, target: "b" }],
    default: "a",
  };
  expect(render(placement(c))).toContain("Default");
  expect(controlIssue(placement(c))).toBe("");
  for (const config of [
    { ...c, default: "" },
    { ...c, cases: [...c.cases, ...c.cases] },
    { ...c, cases: [{ value: "1", target: "b" }] },
  ])
    expect(controlIssue(placement(config))).toBeTruthy();
});
test("bounds and Collect key preview", () => {
  const it = {
    kind: "iterator",
    collection: "/items",
    limit: 3,
    concurrency: 2,
    body: "a",
    join: "b",
  };
  const s = placement(it);
  s.bounds = s.control;
  expect(controlIssue(s)).toBe("");
  for (const patch of [
    { limit: 4 },
    { concurrency: 3 },
    { limit: 0 },
    { collection: "bad" },
  ])
    expect(controlIssue({ ...s, control: { ...it, ...patch } })).toBeTruthy();
  const html = render(placement({ kind: "collect", retries: 1 }));
  expect(html).toContain("pipeline");
  expect(html).toContain("renewals");
  expect(controlIssue(placement({ kind: "collect", retries: 2 }))).toBeTruthy();
});
