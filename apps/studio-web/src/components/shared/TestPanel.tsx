import { NativeSelect, NativeSelectOption } from "@accord360/ui";
import { useId, useState } from "react";
import { Button, Textarea } from "@accord360/ui";
import "./TestPanel.css";

type Props = {
  kind: string;
  initialInput: string;
  onRun: (input: unknown) => Promise<unknown>;
  disabledReason?: string;
};

function parse(value: string, field: string): unknown {
  try {
    return JSON.parse(value);
  } catch {
    throw new Error(
      `${field} must be valid JSON. Wrap strings in double quotes.`,
    );
  }
}

function canonical(value: unknown): string | undefined {
  return JSON.stringify(value, (_, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(
          Object.keys(item)
            .sort()
            .map((key) => [key, item[key]]),
        )
      : item,
  );
}

function defaultMode(kind: string, input: string) {
  if (!input.trim()) return /^(agent|model)$/i.test(kind) ? "Text" : "JSON";
  try {
    JSON.parse(input);
    return "JSON";
  } catch {
    return "Text";
  }
}

export function TestPanel(props: Props) {
  return (
    <TestEditor
      key={JSON.stringify([props.kind, props.initialInput])}
      {...props}
    />
  );
}

function TestEditor({ kind, initialInput, onRun, disabledReason }: Props) {
  const id = useId();
  const [mode, setMode] = useState(() => defaultMode(kind, initialInput));
  const [input, setInput] = useState(initialInput);
  const [expected, setExpected] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [result, setResult] = useState<{ output: string; match?: boolean }>();

  function clear() {
    setError("");
    setResult(undefined);
  }

  async function run() {
    if (busy || disabledReason) return;
    clear();
    setBusy(true);
    try {
      const value = mode === "JSON" ? parse(input, "Input") : input;
      const target = expected.trim()
        ? parse(expected, "Expected output")
        : undefined;
      const actual = await onRun(value);
      setResult({
        output: JSON.stringify(actual, null, 2) ?? String(actual),
        match:
          target === undefined
            ? undefined
            : canonical(actual) === canonical(target),
      });
    } catch (cause) {
      setError(
        (cause instanceof Error ? cause.message : String(cause)) ||
          "Test failed.",
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="studio-test-panel" aria-labelledby={id}>
      <div className="studio-test-heading">
        <h3 id={id}>Test {kind}</h3>
        <label>
          Input format{" "}
          <NativeSelect
            disabled={busy}
            value={mode}
            onChange={(event) => {
              clear();
              setMode(event.target.value);
            }}
          >
            <NativeSelectOption>JSON</NativeSelectOption>
            <NativeSelectOption>Text</NativeSelectOption>
          </NativeSelect>
        </label>
      </div>
      <label htmlFor={id + "-input"}>Input</label>
      <Textarea
        id={id + "-input"}
        rows={5}
        disabled={busy}
        value={input}
        spellCheck={mode === "Text"}
        onChange={(event) => {
          clear();
          setInput(event.target.value);
        }}
      />
      <label htmlFor={id + "-expected"}>Expected output (optional JSON)</label>
      <Textarea
        id={id + "-expected"}
        rows={3}
        disabled={busy}
        value={expected}
        spellCheck={false}
        placeholder={'For example, "hello" or {"ok": true}'}
        onChange={(event) => {
          clear();
          setExpected(event.target.value);
        }}
      />
      {disabledReason && <p id={id + "-reason"}>{disabledReason}</p>}
      <div>
        <Button
          type="button"
          disabled={busy || !!disabledReason}
          aria-describedby={disabledReason ? id + "-reason" : undefined}
          onClick={run}
        >
          {busy ? "Running…" : "Run test"}
        </Button>
      </div>
      {error && <p role="alert">{error}</p>}
      <div role="status" aria-atomic="true">
        {busy && "Test in progress"}
        {result && (
          <>
            <strong>Actual output</strong>
            {result.match !== undefined && (
              <p>
                {result.match
                  ? "Matches expected output"
                  : "Does not match expected output"}
              </p>
            )}
            <pre tabIndex={0} aria-label="Actual output">
              {result.output}
            </pre>
          </>
        )}
      </div>
    </section>
  );
}
