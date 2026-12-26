import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { canTest, ModelSelector } from "../src/components/agents/ModelSelector";
import type { Profiles } from "../src/api";
const eligible: Profiles["eligible"] = ["fast", "careful"].map((key, i) => ({
  key,
  label: key,
  value: key + "@v2",
  revision: "v2",
  model: "same",
  evidence: i ? "live" : "offline",
  calls: 4,
  max_output_tokens: i ? 512 : 128,
}));
function view(model: string, entries = eligible, label = "Test model") {
  return renderToStaticMarkup(
    <ModelSelector
      label={label}
      profiles={{
        eligible: entries,
        excluded: [{ key: "old", reason: "thinking" }],
      }}
      choices={entries.map((p) => p.value)}
      select={() => {}}
      model={model}
      disabled={false}
    />,
  );
}
test("editor and playground explain distinct profiles for one model, respecting agent scope", () => {
  const html = view("fast@v2");
  for (const text of [
    'aria-label="Test model"',
    "fast · same",
    "careful · same",
    "Offline evidence",
    "128 output tokens",
    "thinking setting",
  ])
    expect(html).toContain(text);
  const one = view("careful@v2", eligible.slice(1), "Model");
  expect(one).toContain("Live evidence");
  expect(one).toContain('aria-label="Model"');
  expect(one).not.toContain("fast");
});
test("no implicit replacement for stale drafts or empty evidence", () => {
  expect(view("fast@v1")).toContain("Selection expired");
  expect(view("fast@v2", [])).toContain("No compatible profiles");
  expect(view("fast@v2", [])).toContain("disabled");
  for (const mode of ["published", "draft", "compare"])
    expect(canTest(mode, "fast@v2", "fast@v2", [])).toBe(false);
  expect(canTest("compare", "fast@v2", "fast@v1", ["fast@v2"])).toBe(false);
  expect(
    canTest("compare", "fast@v2", "careful@v2", ["fast@v2", "careful@v2"]),
  ).toBe(true);
});
