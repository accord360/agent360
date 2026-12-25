import { expect, test } from "bun:test";
import {
  createMemoryHistory,
  RouterContextProvider,
} from "@tanstack/react-router";
import { renderToStaticMarkup } from "react-dom/server";
import { ProjectList } from "../src/components/project/ProjectBrowser";
import { getRouter } from "../src/router";
import { projectKinds, type ProjectEntry } from "../src/api/project-components";
import { studioSearch } from "../src/navigation";

const project: ProjectEntry[] = projectKinds.map((kind) => ({
  kind,
  key: kind + "/test",
  name: "Test " + kind,
  files: [kind + "s/test.rs"],
  owners: kind === "surface" ? [{ key: "agent/test", name: "Owner" }] : [],
  usages:
    kind === "step" ? [{ key: 'step/["flow","test"]', name: "Flow" }] : [],
}));

async function render(path: string, entries?: ProjectEntry[]) {
  const router = getRouter();
  router.update({ history: createMemoryHistory({ initialEntries: [path] }) });
  await router.load();
  const { kind, q } = studioSearch(router.state.matches.at(-1)!.search);
  return renderToStaticMarkup(
    <RouterContextProvider router={router}>
      <ProjectList project={entries} kind={kind} search={q ?? ""} />
    </RouterContextProvider>,
  );
}
test("project overview links to permitted editors, steps and attached agents", async () => {
  const html = await render("/components", project);
  for (const kind of projectKinds)
    expect(html).toContain('id="project-' + kind + '"');
  for (const path of ["agents", "workflows", "steps", "tools"])
    expect(html).toContain('href="/' + path + "?component=");
  expect(html).toContain("tab=surfaces");
  expect(html).toContain("tab=graph");
  expect(html).toContain(">Flow</a>");
  expect(html).not.toContain('href="/surfaces');
});
test("bookmarked group, search and unavailable states are distinct", async () => {
  const filtered = await render("/components?kind=tool&q=test.rs", project);
  expect(filtered).toContain("tools/test.rs");
  expect(filtered).not.toContain("agents/test.rs");
  expect(filtered).toContain("q=test.rs");
  expect(studioSearch({ kind: "prompt" })).toEqual({});
  expect(await render("/components?q=absent", project)).toContain(
    "Clear search",
  );
  expect(await render("/components", [])).toContain("No registered");
  expect(await render("/components")).toContain("unavailable");
});
