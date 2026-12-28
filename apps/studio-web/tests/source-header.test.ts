import { expect, test } from "bun:test";
import { sourceSummary } from "../src/components/project/SourceHeader";
import type { App, Rights } from "../src/api";
import type { View } from "../src/api/sources";
const app: App = {
  application: "gtm-agents-demo",
  release: "demo",
  generation: 1,
  workspace: {
    tenant: "local",
    project: "default",
    environment: "development",
  },
};
const root = "apps/examples/gtm-agents",
  commit = "1".repeat(40);
const checkout = {
  repository: "local/demo",
  directory: root,
  branch: null,
  commit,
} as Rights["checkout"];
const view = {
  binding: {
    identity: {
      tenant: "local",
      project: { id: "default", application: app.application, root },
      repository: "42",
    },
    locator: "accord360/agent360",
    revision: { name: "main", detached: false, commit },
  },
  deployed: "2".repeat(40),
} as View;
test("trusted checkout without a remote uses the approved name and supports detached HEAD", () => {
  expect(sourceSummary({ app, checkout })).toEqual({
    repository: "local/demo",
    branch: "Detached HEAD",
    root,
    commit,
    deployed: null,
  });
  expect(
    sourceSummary({ app, checkout: { ...checkout!, branch: "feature/demo" } })
      ?.branch,
  ).toBe("feature/demo");
});
test("runtime-only and mismatched projects never inherit Git details", () => {
  const props = { app, checkout: undefined };
  expect(sourceSummary(props)).toBeUndefined();
  expect(
    sourceSummary(props, { ...view, runtime_mismatch: true }),
  ).toBeUndefined();
  for (const change of [
    { application: "other" },
    { workspace: { ...app.workspace, tenant: "other" } },
    { workspace: { ...app.workspace, project: "other" } },
  ]) {
    expect(
      sourceSummary({ ...props, app: { ...app, ...change } }, view),
    ).toBeUndefined();
  }
  expect(sourceSummary(props, view)).toEqual({
    repository: "accord360/agent360",
    branch: "main",
    root,
    commit,
    deployed: view.deployed,
  });
});
