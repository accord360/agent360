import { expect, test } from "bun:test";
import { renderToStaticMarkup as render } from "react-dom/server";
import type { Detail } from "../src/api";
import {
  PinnedSettings,
  SettingsComparison,
} from "../src/components/source/SettingsComparison";

const config = (n: number) => ({ max_model_calls: n });
const detail: Detail = {
  generation: 7,
  component: {
    kind: "agent",
    id: "gtm",
    references: [],
    schema: {},
    config: config(4),
  },
  default: config(4),
  reviewed: {
    status: "verified",
    active: { commit: "a".repeat(40), config: config(4), effective_limit: 3 },
    candidate: { commit: "b".repeat(40), config: config(8) },
  },
};
test("checkout, draft and candidate never replace running or pinned settings", () => {
  const page = render(
    <SettingsComparison
      detail={detail}
      checkout={config(5)}
      draft={config(6)}
    />,
  );
  expect(page).toContain("Checkout");
  expect(page).toContain("Effective limit 3");
  expect(page).toContain("bbbbbbbbbb");
  expect(page).toMatch(
    /<td[^>]*>6.*<td[^>]*>5.*<td[^>]*>4.*<td[^>]*>8.*<td[^>]*>4/s,
  );
  const old = render(
    <PinnedSettings
      settings={{
        commit: "a".repeat(40),
        settings: "d".repeat(64),
        limits: { gtm: 4 },
      }}
    />,
  );
  expect(old).toContain("gtm · 4 model calls");
  expect(old).not.toContain("bbbbbbbbbb");
  expect(render(<PinnedSettings settings={{ unavailable: true }} />)).toContain(
    "unavailable",
  );
  expect(render(<PinnedSettings settings={null} />)).toBe("");
});
test("restricted, missing and invalid candidates stay distinct", () => {
  expect(
    render(<SettingsComparison detail={{ ...detail, reviewed: null }} />),
  ).toBe("");
  for (const [candidate, label] of [
    [null, "None selected"],
    [{ unavailable: true }, "Unavailable"],
    [{ removed: true }, "Removed"],
  ] as const) {
    const result = render(
      <SettingsComparison
        detail={{
          ...detail,
          reviewed: { status: "local", candidate, drift: true },
        }}
        checkout={null}
        draft={null}
      />,
    );
    expect(result).toContain(label);
    expect(result).toContain("No draft");
    expect(result).toContain("SDK default");
    expect(result).toContain("Database settings differ");
  }
});

import { compareFields } from "../src/comparison";
test("identity, structural equality and partial coverage", () => {
  const a = { a: { x: null, y: { a: 1, b: 2 } }, b: { x: 1 } };
  const b = { a: { y: { b: 2, a: 1 } }, b: { x: null, z: 2 } };
  expect(compareFields(a, b).map((r) => r.change)).toEqual([
    "Removed",
    "",
    "Changed",
    "Added",
  ]);
  expect(compareFields(a, b, false).map((r) => r.change)).toEqual([
    "",
    "Changed",
  ]);
});
test("GTM running ceiling is distinct from a higher candidate", () => {
  const view = (active: number, effective_limit?: number) =>
    render(
      <SettingsComparison
        detail={{
          ...detail,
          reviewed: {
            status: "verified",
            active: { config: config(active), effective_limit },
            candidate: { config: config(8) },
          },
        }}
      />,
    );
  expect(view(8, 4)).toContain(
    "8<small>Configured maximum · Effective limit 4",
  );
  expect(view(8, 4)).not.toContain("Running locally");
  expect(view(4)).toContain("8<strong");
  expect(view(4)).toContain("Changed vs running");
  expect(view(4)).not.toContain("ceiling");
  expect(view(8)).not.toContain("ceiling");
});
