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
  expect(page).toMatch(/<td>6<\/td><td>5<\/td><td>8<\/td><td>4/);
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
