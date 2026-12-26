import { expect, test } from "bun:test";
import { renderToStaticMarkup as render } from "react-dom/server";
import {
  DeploymentReview,
  type Deployment,
} from "../src/components/project/DeploymentPanel";

test("deployment comparison gates unresolved overrides and hidden drafts", () => {
  const view: Deployment = {
    ticket: "hidden-ticket",
    repository: "org/mono",
    root: "apps/gtm",
    branch: "main",
    commit: "c".repeat(40),
    active: null,
    artifact: "d".repeat(64),
    settings: "e".repeat(64),
    workspace: { tenant: "tenant", project: "gtm", environment: "stage" },
    comparison: null,
  };
  const show = (comparison: Deployment["comparison"]) =>
    render(
      <DeploymentReview
        plan={{ ...view, comparison }}
        busy={false}
        activate={() => {}}
      />,
    );
  const html = show({
    generation: 4,
    hidden: 1,
    differences: [
      {
        key: "agent/gtm",
        id: "hidden-id",
        origin: "catalog",
        base: 4,
        existing: 4,
        reviewed: 8,
      },
    ],
  });
  for (const text of [
    "org/mono",
    "apps/gtm",
    "agent/gtm",
    "outside your access",
    "Discard catalog",
    'disabled=""',
    "Activate cccccccccc",
  ])
    expect(html).toContain(text);
  expect(html).not.toContain("hidden-ticket");
  expect(show(null)).not.toContain('disabled=""');
});
