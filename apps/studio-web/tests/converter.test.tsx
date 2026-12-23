import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Presentation } from "../src/components/agents/ReactChat";
const value = {
  root: {
    kind: "Card",
    id: "root",
    children: [
      {
        kind: "Row",
        id: "row",
        children: [
          { kind: "Text", id: "a", text: "<script> & 14 seats" },
          {
            kind: "Button",
            id: "b",
            token: "opaque",
            children: [{ kind: "Text", id: "c", text: "View details" }],
          },
        ],
      },
    ],
  },
};
test("native accessible card escapes content and never serializes opaque tokens", () => {
  const html = renderToStaticMarkup(
    <Presentation value={value} onAction={async () => {}} />,
  );
  expect(html).toContain("&lt;script&gt;");
  expect(html).toContain("sm:flex-row");
  expect(html).toContain("<button");
  expect(html).toContain("View details");
  expect(html).not.toContain("opaque");
  expect(html).not.toContain(" disabled=");
  const preview = renderToStaticMarkup(<Presentation value={value} />);
  expect(preview).toContain(" disabled=");
  expect(renderToStaticMarkup(<Presentation value={{ deleted: true }} />)).toBe(
    "",
  );
});

test("paired replies show one rich view or independently readable text", () => {
  const pair = { a2ui: [{}], text: "Readable summary" };
  expect(renderToStaticMarkup(<Presentation value={pair} />)).toContain(
    "Readable summary",
  );
  const html = renderToStaticMarkup(
    <Presentation value={{ ...pair, ui: value }} />,
  );
  expect(html).toContain("View details");
  expect(html).not.toContain("Readable summary");
});
