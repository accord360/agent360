import { expect, test } from "bun:test";
import { createElement } from "react";
import { renderToString } from "react-dom/server";
import { Route } from "../src/routes/index";

test("Studio renders session discovery before exposing token entry", () => {
  const html = renderToString(createElement(Route.options.component!));
  expect(html).not.toContain('name="token"');
  expect(html).not.toContain("Connect to your application");
  expect(html).toContain('role="status"');
});
