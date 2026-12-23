import { Textarea } from "@accord360/ui";
import { useState } from "react";
import { Button } from "@accord360/ui";
import { api, type Detail } from "../../api";
function canonical(v: unknown): unknown {
  if (Array.isArray(v)) return v.map(canonical);
  if (v !== null && typeof v === "object")
    return Object.fromEntries(
      Object.entries(v)
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([k, value]) => [k, canonical(value)]),
    );
  return v;
}
export function StepTest({ detail }: { detail: Detail }) {
  const [input, setInput] = useState("");
  const [expected, setExpected] = useState("");
  const [result, setResult] = useState<{ output: unknown; match?: boolean }>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function test() {
    setError("");
    setResult(undefined);
    setBusy(true);
    try {
      const value = JSON.parse(input);
      const compare = expected.trim() ? JSON.parse(expected) : undefined;
      const { output } = await api<{ output: unknown }>({
        action: "test-step",
        id: detail.component.id,
        config: { input: value },
      });
      setResult({
        output,
        match:
          compare === undefined
            ? undefined
            : JSON.stringify(canonical(output)) ===
              JSON.stringify(canonical(compare)),
      });
    } catch (e) {
      setError(
        e instanceof SyntaxError
          ? "Use valid JSON. Enclose text in double quotes."
          : e instanceof Error
            ? e.message
            : "Test failed.",
      );
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="step-test">
      <h3>Test step</h3>
      {!detail.testable ? (
        <small>
          Unavailable. Only explicitly approved pure steps with execute access
          can run here. Agent, tool and workflow calls are excluded.
        </small>
      ) : (
        <>
          <small>Runs this function only. JSON strings require quotes.</small>
          <label>
            Input JSON
            <Textarea
              rows={2}
              disabled={busy}
              placeholder={'"Demo agenda"'}
              value={input}
              onChange={(e) => {
                setInput(e.target.value);
                setResult(undefined);
              }}
            />
          </label>
          <label>
            Expected output (optional)
            <Textarea
              rows={2}
              disabled={busy}
              value={expected}
              onChange={(e) => {
                setExpected(e.target.value);
                setResult(undefined);
              }}
            />
          </label>
          <Button disabled={busy || !input.trim()} onClick={test}>
            Run test
          </Button>
          {error && <p role="alert">{error}</p>}
          {result && (
            <div role="status">
              <b>
                {result.match === undefined
                  ? "Actual output"
                  : result.match
                    ? "Output matches"
                    : "Output mismatch"}
              </b>
              <pre>{JSON.stringify(result.output, null, 2)}</pre>
            </div>
          )}
        </>
      )}
    </div>
  );
}
