import { expect, test } from "bun:test";
import { createElement } from "react";
import { renderToString } from "react-dom/server";
import { getRouter } from "../src/router";
import { RouterProvider, createMemoryHistory } from "@tanstack/react-router";

test("Studio renders session discovery before exposing token entry", async () => {
  const router = getRouter();
  router.update({
    history: createMemoryHistory({ initialEntries: ["/agents"] }),
  });
  await router.load();
  const html = renderToString(createElement(RouterProvider, { router }));
  expect(html).not.toContain('name="token"');
  expect(html).not.toContain("Connect to your application");
  expect(html).toContain('role="status"');
});

test("Studio matches direct links and returns an actionable 404", async () => {
  const router = getRouter();
  const history = createMemoryHistory({
    initialEntries: ["/runs/sample?view=operations"],
  });
  router.update({ history });
  await router.load();
  const match = router.state.matches.at(-1)!;
  expect(match.routeId).toBe("/_studio/runs/$runId");
  expect(match.params.runId).toBe("sample");
  expect(match.search.view).toBe("operations");
  for (const path of [
    "/",
    "/agents",
    "/components",
    "/workflows",
    "/triggers",
    "/triggered-workflows",
    "/steps",
    "/tools",
    "/runs",
  ]) {
    history.push(path);
    await router.load();
    expect(router.state.matches.at(-1)?.status).toBe("success");
    expect(router.state.matches.at(-1)?.pathname).toBe(path);
  }
  history.push("/missing-page");
  await router.load();

  const html = renderToString(createElement(RouterProvider, { router }));
  expect(html).toContain("Page not found");
  expect(html).toContain("Back to Dashboard");
});
