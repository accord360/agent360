import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { executionPath, type Visit } from "../src/execution";
import type { Exchange } from "../src/components/runs/Exchange";
import {
  ExecutionInspector,
  VisitDetails,
} from "../src/components/runs/ExecutionInspector";

const attempt = (number: number, span_id?: string) => ({
  number,
  span_id,
  start: 10,
  outcome: "succeeded",
  loops: [],
});
const visit = (
  node: string,
  order: number,
  ...attempts: Visit["attempts"]
): Visit => ({
  node,
  order,
  attempts,
  targets: [],
  status: "completed",
});
const first = visit("gtm-flow", 0, attempt(1));
const second = visit("generate-response", 1, attempt(1, "generate"));
const again = visit("gtm-flow", 2, attempt(1), attempt(2));
const legacy = {
  node: first.node,
  order: 0,
  number: 1,
  input_message: "question",
  output_message: "question",
} as const;
const exchange: Exchange = {
  question: { ref: "q", text: "Ask <this>" },
  answer: { ref: "a", text: "Answer" },
  details: {
    generate: { input_message: "question", output_message: "answer" },
  },
  legacy_attempts: [
    legacy,
    {
      ...legacy,
      order: 2,
      number: 2,
      input_message: "answer",
      output_message: null,
    },
  ],
};

function select(visits: Visit[], data: Exchange | null) {
  const path = executionPath({ visits }, data);
  return (node: string) =>
    renderToStaticMarkup(
      <VisitDetails
        visits={path.visits.get(node) ?? []}
        messages={path.messages}
      />,
    );
}

test("switching nodes retains independent visits, retries and partial values", () => {
  const panel = select([first, second, again], exchange);
  const html = panel(first.node);
  expect(
    html
      .match(/<dd>.*?<\/dd>/g)
      ?.map((row) => (row.includes("Unavailable") ? "gap" : row)),
  ).toEqual([
    "<dd>Ask &lt;this&gt;</dd>",
    "<dd>Ask &lt;this&gt;</dd>",
    "gap",
    "gap",
    "<dd>Answer</dd>",
    "gap",
  ]);
  expect(panel(second.node)).toContain("<dt>Output</dt><dd>Answer</dd>");
  expect(panel(second.node)).not.toContain("Attempt 2");
  expect(panel("skipped")).toBe("");
  expect(panel(first.node)).toBe(html);
});

test("ambiguous, withheld and missing evidence never borrows other messages", () => {
  const unlinked = (visits: Visit[], data: Exchange | null = exchange) => {
    const html = select(visits, data)(visits[0].node);
    expect(html).toContain("Unavailable");
    expect(html).not.toMatch(/Ask|Answer/);
  };
  unlinked([first], null);
  unlinked([first], { ...exchange, question: null });
  unlinked([first], { ...exchange, legacy_attempts: [legacy, legacy] });
  unlinked([first, first]);
  unlinked([visit(first.node, 0, attempt(1), attempt(1))]);
  unlinked([visit("wrong", 0, attempt(1))]);
  unlinked([visit(first.node, 3, attempt(1))]);
  unlinked([visit(first.node, 0, attempt(2))]);
  unlinked([visit(first.node, 0, attempt(1, "missing"))]);
  unlinked([second, visit("other", 3, attempt(1, "generate"))]);
});

test("missing plan, no attempts and empty retained text stay distinct", () => {
  const html = renderToStaticMarkup(
    <ExecutionInspector
      flow={{ visits: [first, visit("waiting", 1)] }}
      exchange={{ ...exchange, question: { ref: "q", text: "" } }}
    />,
  );
  expect(html).toContain("saved plan is unavailable");
  expect(html).toContain("No attempt recorded");
  expect(html).toContain("Empty text");
  expect(html).not.toContain("Answer");
});
