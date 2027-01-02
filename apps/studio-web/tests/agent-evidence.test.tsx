import { expect, test } from "bun:test";
import { renderToStaticMarkup as render } from "react-dom/server";
import {
  VersionDiff,
  attribution,
} from "../src/components/agents/AgentVersions";
import {
  batchSummary,
  testVersion,
} from "../src/components/shared/AutomatedTests";
test("partial suites and execution evidence", () => {
  expect(batchSummary(6, 2, 1, 1)).toBe(
    "Stopped. 2 passed · 1 assertion failures · 1 execution errors · 2 unrun",
  );
  expect(testVersion(3)).toContain("unconfirmed");
  expect(testVersion(5, { tested_generation: 3 })).toBe("Tested generation 3");
});
test("historical comparison tracks deletions, independent attribution and restricted coverage", () => {
  const a = {
    generation: 3,
    release: "a",
    complete: true,
    config: { "agent/a": { name: "prior", removed_field: "private" } },
  };
  const b = {
    generation: 2,
    release: "b",
    complete: true,
    config: { "agent/a": { name: "next", added_field: null } },
  };
  const page = render(<VersionDiff from={a} to={b} />);
  expect(page).toMatch(/Generation 3 → 2.*Changed.*Removed.*Added/s);
  expect(page).toContain("Unassigned");
  expect(attribution({ ...a, published_by_viewer: true })).toContain(
    "Published by you",
  );
  expect(attribution(a)).toContain("Author unavailable");
  expect(attribution({ ...a, author: "A" })).toBe(
    "A · Publication time unavailable",
  );
  expect(attribution({ ...b, published_ms: 0 })).not.toContain(
    "time unavailable",
  );
  const partial = render(
    <VersionDiff from={a} to={{ ...b, complete: false }} />,
  );
  expect(partial).toContain("Partial comparison");
  expect(partial).not.toContain("private");
});
