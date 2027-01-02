import { test, expect } from "bun:test";
import { renderToStaticMarkup as render } from "react-dom/server";
import {
  AgentNavigation,
  AgentAccess,
} from "../src/components/agents/AgentNavigation";
import { detailTabs, studioSearch } from "../src/navigation";
import type { Rights } from "../src/api";
test("retired Source links preserve context and other libraries", () => {
  const agent = { component: "agent/gtm", q: "gtm" };
  expect(studioSearch({ ...agent, tab: "source" })).toEqual(agent);
  expect(studioSearch({ ...agent, tab: "chat" }).tab).toBe("playground");
  expect(studioSearch({ component: "workflow/w", tab: "source" }).tab).toBe("source");
});
test("flat eligible destinations in both controls", () => {
  const page = render(
    <AgentNavigation
      tabs={detailTabs("agent")}
      active="Runs"
      visit={() => {}}
    />,
  );
  expect(page).not.toMatch(/Configure|Evaluate|Govern|optgroup/);
  expect(page.match(/Settings.*?Tools.*?Surfaces.*?Runs.*?Tests.*?Versions.*?Where used/gs)).toHaveLength(2);
  expect(page.match(/aria-current="page"/g)).toHaveLength(1);
  expect(page).toContain('aria-label="Agent destination"');
  expect(page).not.toMatch(/Instructions|Source|Playground/);
  expect(page).toContain('aria-current="page"');
});
test("mixed and linked grants", () => {
  const show = (tab: string, linked = false, mapped = false) =>
    render(
      <AgentAccess
        tab={tab}
        mapped={mapped}
        rights={{ edit: true, preview: true, publish: false, linked } as Rights}
        review={() => {}}
      />,
    );
  expect(show("Settings")).toContain("still review");
  expect(show("Versions")).toContain("publish permission");
  expect(show("Tools", true)).not.toContain("Open source review");
  expect(show("Tools", true, true)).toContain("Open source review");
});
