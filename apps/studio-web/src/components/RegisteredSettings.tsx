import { SchemaField } from "./shared/SchemaField";
import { schemaIssue, isObject } from "../schemaRules";
import {
  Button,
  NativeSelect,
  NativeSelectOption,
  TextField,
} from "@accord360/ui";
import { useState } from "react";
import type { Item, Component } from "../api";

// Source-owned registrations have no runtime mutation endpoint.
export function RegisteredSettings({
  output,
  component: c,
  binding,
  items,
  storage,
  allowed,
  open,
}: {
  output?: unknown;
  component: Component;
  binding?: Item;
  items: Item[];
  storage: string;
  allowed: boolean;
  open: (k: string) => void;
}) {
  const current = binding
    ? {
        trigger: binding.trigger,
        agent: binding.references?.find((k) => k.startsWith("agent/")),
        workflow: binding.destination,
      }
    : c.config;
  const field = binding ? "workflow" : c.kind === "tool" ? null : "max_steps";
  const render = (v: unknown) =>
    typeof v === "string" ? v : JSON.stringify(v, null, 2);
  const base = {
    ...(field ? { [field]: String(current[field]) } : {}),
    ...(!binding
      ? {
          input_schema: isObject(c.config.input) ? c.config.input : null,
          output_schema: isObject(output) ? output : null,
        }
      : {}),
  };
  const original = render(base);
  function decode(saved: string): Record<string, unknown> {
    if (!saved) return base;
    try {
      const parsed = JSON.parse(saved);
      if (
        isObject(parsed) &&
        ("input_schema" in parsed || "workflow" in parsed)
      )
        return { ...base, ...parsed };
      if (!field && isObject(parsed)) return { ...base, input_schema: parsed };
    } catch {}
    return field ? { ...base, [field]: saved } : base;
  }
  function read() {
    try {
      return localStorage.getItem(storage) ?? "";
    } catch {
      return "";
    }
  }
  const [snapshot, setSnapshot] = useState(read),
    [editing, edit] = useState(false),
    [review, setReview] = useState(false),
    [error, fail] = useState("");
  const [draft, update] = useState(() => decode(snapshot));
  const value = render(draft);
  const text = field ? String(draft[field]) : "";
  const set = (v: string) => {
    if (field) update({ ...draft, [field]: v });
    fail("");
  };
  const invalid =
    !!schemaIssue(draft.input_schema ?? null, true) ||
    !!schemaIssue(draft.output_schema ?? null, true);
  const flows = items.filter((i) => i.kind === "workflow");
  const names: Record<string, string> = {
    input: "Input contract",
    output: "Output contract",
    max_steps: "Maximum steps",
    workflow: "Workflow",
  };
  function submit() {
    if (
      field === "max_steps" &&
      (!/^[1-9][0-9]*$/.test(text) || !Number.isSafeInteger(Number(text)))
    )
      return fail("Enter a positive whole number.");
    if (field === "workflow" && !flows.some((i) => i.key === text))
      return fail("Select a visible workflow.");
    if (!review) return setReview(true);
    try {
      if (read() !== snapshot)
        return fail("Draft changed in another tab. Reload first.");
      if (value === original) localStorage.removeItem(storage);
      else localStorage.setItem(storage, value);
      setSnapshot(value === original ? "" : value);
      edit(false);
      setReview(false);
    } catch {
      fail("Browser storage unavailable.");
    }
  }
  return (
    <section className="registered-settings">
      <dl>
        {Object.entries(current)
          .filter(([k, v]) => v !== undefined && !isObject(v))
          .map(([k, v]) => (
            <div key={k}>
              <dt>{names[k] ?? k.replaceAll("_", " ")}</dt>
              <dd>
                {binding && typeof v === "string" ? (
                  <Button variant="ghost" onClick={() => open(v)}>
                    {items.find((i) => i.key === v)?.name || v.split("/")[1]}
                  </Button>
                ) : (
                  <pre>{render(v)}</pre>
                )}
              </dd>
            </div>
          ))}
      </dl>
      <p>
        Registered in application code. Changes here are inactive proposals
        saved in this browser only.
      </p>
      {snapshot && !editing && (
        <>
          <h3>Local draft · Inactive</h3>
          <pre>{snapshot}</pre>
        </>
      )}
      {editing && (
        <>
          {field && (
            <label>
              {names[field]}
              {field === "workflow" ? (
                <NativeSelect
                  value={text}
                  onChange={(e) => set(e.target.value)}
                  disabled={review}
                >
                  {flows.map((i) => (
                    <NativeSelectOption key={i.key} value={i.key}>
                      {i.id}
                    </NativeSelectOption>
                  ))}
                </NativeSelect>
              ) : (
                <TextField
                  type="number"
                  min={1}
                  value={text}
                  disabled={review}
                  onChange={(e) => set(e.target.value)}
                />
              )}
            </label>
          )}
        </>
      )}
      {!binding &&
        ["input_schema", "output_schema"].map((name) => (
          <SchemaField
            key={name + String(editing) + String(review)}
            local
            name={name}
            disabled={!editing || review}
            value={editing ? draft[name] : base[name as keyof typeof base]}
            change={(v) => update({ ...draft, [name]: v })}
          />
        ))}
      {editing && (
        <>
          {review && (
            <>
              <h3>Review local change</h3>
              <div className="diff">
                <pre>{original}</pre>
                <pre>{value}</pre>
              </div>
            </>
          )}
          {error && <p role="alert">{error}</p>}
        </>
      )}
      {allowed && (
        <footer>
          {!editing ? (
            <Button onClick={() => edit(true)}>Edit settings</Button>
          ) : (
            <>
              <Button
                variant="secondary"
                onClick={() => {
                  update(decode(snapshot));
                  edit(false);
                  fail("");
                  setReview(false);
                }}
              >
                Cancel
              </Button>
              <Button
                disabled={invalid || value === render(decode(snapshot))}
                onClick={submit}
              >
                {review ? "Save local draft" : "Review and save"}
              </Button>
            </>
          )}
        </footer>
      )}
    </section>
  );
}
