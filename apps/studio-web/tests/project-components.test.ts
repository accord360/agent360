import { expect, test } from "bun:test";
import { realpathSync, mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import type { App, Item } from "../src/api";
import { projectComponents } from "./migration/project-components.server";
import { groupProject } from "../src/api/project-components";

const app: App = {
  application: "gtm-agents-demo",
  generation: 1,
  release: "fixture",
  workspace: {
    tenant: "local",
    project: "default",
    environment: "development",
  },
};
function item(kind: string, id: string): Item {
  return { kind, id, key: kind + "/" + id };
}
const catalog = [
  item("agent", "gtm"),
  item("agent", "unknown"),
  item("workflow", "gtm-flow"),
  ...["gtm-flow", "hr-flow"].map((flow) => ({
    ...item("step", JSON.stringify([flow, "generate-response"])),
    definition: "generate_response",
    version: "1",
  })),
  item("tool", "qualify_lead"),
  item("surface", "web"),
  item("binding", '["gtm","web"]'),
  item("binding", '["hr","web"]'),
  item("prompt", "gtm"),
  item("trigger", "notification-test"),
  item("builtin", "sdk.reply"),
];
test("project browser intersects GTM bindings and grants, groups shared steps and keeps owner links scoped", () => {
  const prior = process.env.AGENT360_COMPONENT_ROOT;
  try {
    process.env.AGENT360_COMPONENT_ROOT = realpathSync(
      resolve(import.meta.dir, "../../examples/gtm-agents"),
    );
    const project = projectComponents(app, catalog, true, true)!;
    expect(
      groupProject(project, "").map((g) => [g.title, g.entries.length]),
    ).toEqual([
      ["Agents", 1],
      ["Workflows", 1],
      ["Steps", 1],
      ["Tools", 1],
      ["Channels", 1],
    ]);
    expect(project.find((x) => x.kind === "step")?.usages).toHaveLength(2);
    expect(
      project.find((x) => x.kind === "surface")?.owners.map((o) => o.key),
    ).toEqual(["agent/gtm"]);
    expect(
      groupProject(project, "QUALIFY_LEAD.rs").flatMap((x) =>
        x.entries.map((i) => i.key),
      ),
    ).toEqual(["tool/qualify_lead"]);
    expect(
      groupProject(project, "hr flow").flatMap((x) => x.entries),
    ).toHaveLength(1);
    expect(projectComponents(app, catalog, false, true)).toBeUndefined();
    expect(
      projectComponents(
        { ...app, application: "foreign" },
        catalog,
        true,
        true,
      ),
    ).toBeUndefined();
    expect(
      projectComponents(
        { ...app, workspace: { ...app.workspace, tenant: "other" } },
        catalog,
        true,
        true,
      ),
    ).toBeUndefined();
    const limited = projectComponents(
      app,
      [item("surface", "web")],
      true,
      false,
    )!;
    expect(limited).toHaveLength(1);
    expect(limited[0].files).toEqual([]);
    expect(limited[0].owners).toEqual([]);
    expect(projectComponents(app, [], true, true)).toEqual([]);
  } finally {
    if (prior === undefined) delete process.env.AGENT360_COMPONENT_ROOT;
    else process.env.AGENT360_COMPONENT_ROOT = prior;
  }
});

test("invalid map is unavailable and unrelated files never appear", () => {
  const root = realpathSync(
    mkdtempSync(resolve(tmpdir(), "studio-components-")),
  );
  const prior = process.env.AGENT360_COMPONENT_ROOT;
  try {
    process.env.AGENT360_COMPONENT_ROOT = root;
    for (const path of [
      "src/agent360_src/agents/../outside.rs",
      "src/agent360_src/agents/password.rs",
      "/private/test.rs",
      "src/host.rs",
    ]) {
      writeFileSync(
        resolve(root, "studio.bindings.json"),
        JSON.stringify({
          project: app.application,
          version: 1,
          components: { "agent/gtm": [path] },
        }),
      );
      const entries = projectComponents(app, catalog, true, true);
      if (path === "src/host.rs") expect(entries).toEqual([]);
      else expect(entries).toBeUndefined();
    }
  } finally {
    rmSync(root, { recursive: true });
    if (prior === undefined) delete process.env.AGENT360_COMPONENT_ROOT;
    else process.env.AGENT360_COMPONENT_ROOT = prior;
  }
});

test("compiled discovery uses the authenticated build without granting file access", () => {
  const prior = process.env.AGENT360_COMPONENT_ROOT;
  try {
    process.env.AGENT360_COMPONENT_ROOT = "/missing/project";
    const application: App = {
      ...app,
      sources: {
        version: 2,
        project: app.application,
        index_digest: "fixture",
        entries: {
          "memory-policy/test": {
            section: "components",
            writer: null,
            version: 1,
            read_only: "inspect",
            registered: false,
            schema: null,
            dependencies: [],
            files: [],
          },
        },
      },
    };
    expect(
      projectComponents(application, catalog, true, true)?.map((i) => i.key),
    ).toEqual(["memory-policy/test"]);
    expect(
      projectComponents(application, catalog, true, false),
    ).toBeUndefined();
    expect(
      projectComponents(application, catalog, false, true),
    ).toBeUndefined();
  } finally {
    if (prior === undefined) delete process.env.AGENT360_COMPONENT_ROOT;
    else process.env.AGENT360_COMPONENT_ROOT = prior;
  }
});
