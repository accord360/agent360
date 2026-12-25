import { CheckoutComparison } from "./SettingsComparison";
import { useState } from "react";
import {
  Button,
  NativeSelect,
  NativeSelectOption,
  TextField,
  Textarea,
} from "@accord360/ui";
import { useSearch } from "@tanstack/react-router";
import { useSession } from "../Studio";
import { api, type Config } from "../../api";
import { draftScope, readDrafts, type Draft } from "../workflows/Triggers";
import type { SourceFile, Patch, TriggerPlan } from "../../api/checkout";

const options = (values: string[]) =>
  values.map((v) => (
    <NativeSelectOption key={v} value={v}>
      {v}
    </NativeSelectOption>
  ));
const json = (x: unknown) => JSON.stringify(x, null, 2) + "\n";
type Inputs = {
  files: SourceFile[];
  edits: Patch[];
  change: (updates: Patch[]) => void;
  invalid: (state: boolean) => void;
  owner: string;
};
function isSettings(value: unknown) {
  return !!value && typeof value === "object" && !Array.isArray(value);
}
export function SettingsInputs({
  files,
  edits,
  change,
  owner,
  invalid,
}: Inputs) {
  const { app } = useSession().editor;
  const rules =
    app.sources!.entries["configuration/defaults"].schema!.properties;
  const file = files.find((f) => f.owners.includes("configuration/defaults"))!;
  const allowed =
    owner === "configuration/defaults" ? Object.keys(rules) : [owner];
  const [selected, select] = useState(allowed[0]);
  const [error, fail] = useState("");
  const [badFields, setBad] = useState<string[]>([]);
  const draft = edits.find((e) => e.id === file.id)?.next ?? file.text;
  let source: Record<string, Config>;
  let defaults: Record<string, Config>;
  try {
    source = JSON.parse(file.text!);
    defaults = JSON.parse(draft!);
    if (!isSettings(source)) throw Error();
    if (!defaults || Array.isArray(defaults) || typeof defaults !== "object")
      throw Error();
  } catch {
    return (
      <p role="alert">
        Fix invalid source defaults in the checkout before editing.
      </p>
    );
  }
  if (owner.startsWith("restore/")) {
    const agent = owner.slice(8);
    const prepare = async () => {
      try {
        const { versions } = await api<{
          versions: {
            generation: number;
            config: Record<string, Config>;
            complete: boolean;
          }[];
        }>({ action: "agent-history", id: agent });
        const v = versions.find((v) => String(v.generation) === selected);
        const active = versions[0];
        if (
          !v?.complete ||
          !active?.complete ||
          v.generation >= app.generation ||
          json(Object.keys(v.config).sort()) !==
            json(Object.keys(active.config).sort())
        )
          throw Error();
        const next = JSON.parse(file.text!);
        const prompt = files.find((f) => f.owners.includes("prompt/" + agent))!;
        const edits: Patch[] = [];
        for (const [k, value] of Object.entries(v.config)) {
          if (k === "prompt/" + agent && typeof value.text === "string")
            edits.push({ id: prompt.id, next: value.text.trimEnd() + "\n" });
          else if (Object.hasOwn(rules, k)) next[k] = value;
          else if (json(value) !== json(active.config[k])) throw Error();
        }
        if (json(next) !== json(JSON.parse(file.text!)))
          edits.push({ id: file.id, next: json(next) });
        change(edits);
        fail("");
      } catch {
        fail(
          "This version cannot be restored with the current registrations and approved settings. Check the generation and review unsupported changes in Git.",
        );
      }
    };
    return (
      <>
        <p>
          Choose a previous generation from Agent versions. Review the portable
          settings and instructions together.
        </p>
        <TextField
          aria-label="Previous generation"
          type="number"
          min={1}
          max={app.generation - 1}
          value={selected === owner ? "" : selected}
          onChange={(e) => select(e.target.value)}
        />
        <Button variant="secondary" onClick={() => void prepare()}>
          Prepare restore
        </Button>
        {error && <p role="alert">{error}</p>}
      </>
    );
  }
  const rule = rules[selected];
  if (!rule) return <p>No typed settings writer is available.</p>;
  const current = defaults[selected] ?? rule.default;
  function update(field: string, value: unknown) {
    change([
      {
        id: file.id,
        next: json({ ...defaults, [selected]: { ...current, [field]: value } }),
      },
    ]);
  }
  return (
    <div className="portable-fields">
      <CheckoutComparison
        key={selected}
        owner={selected}
        source={source[selected] ?? null}
        draft={draft === file.text ? null : current}
      />
      <NativeSelect
        disabled={badFields.length > 0}
        aria-label="Settings component"
        value={selected}
        onChange={(e) => select(e.target.value)}
      >
        {options(allowed)}
      </NativeSelect>
      {Object.entries<any>(rule.schema.properties).map(([field, prop]) => {
        const value = current[field];
        return (
          <label key={selected + field}>
            {field.replaceAll("_", " ")}
            {prop.type === "boolean" ? (
              <NativeSelect
                value={String(value)}
                onChange={(e) => update(field, e.target.value === "true")}
              >
                {options(["true", "false"])}
              </NativeSelect>
            ) : prop.enum ? (
              <NativeSelect
                value={String(value)}
                onChange={(e) => update(field, e.target.value)}
              >
                {options(prop.enum)}
              </NativeSelect>
            ) : prop.type === "json-schema" ? (
              <Textarea
                rows={5}
                defaultValue={json(value)}
                onChange={(e) => {
                  try {
                    update(field, JSON.parse(e.target.value));
                    const remaining = badFields.filter((f) => f !== field);
                    setBad(remaining);
                    invalid(remaining.length > 0);
                    if (!remaining.length) fail("");
                  } catch {
                    setBad([...new Set([...badFields, field])]);
                    invalid(true);
                    fail("Enter a valid JSON schema or null.");
                  }
                }}
              />
            ) : (
              <TextField
                type={prop.type === "integer" ? "number" : "text"}
                min={prop.minimum}
                max={prop.maximum}
                value={String(value)}
                onChange={(e) =>
                  update(
                    field,
                    prop.type === "integer"
                      ? Number(e.target.value)
                      : e.target.value,
                  )
                }
              />
            )}
          </label>
        );
      })}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}

export function importTrigger(d: Draft): TriggerPlan | undefined {
  const p = d.plan;
  if (!p || p.kind !== d.kind) return;
  if (p.kind === "webhook") {
    const match = /^\/v1\/webhooks\/([a-z][a-z0-9-]{0,62})$/.exec(p.path);
    if (match && p.auth === "inherit" && !p.reference)
      return { action: "create", kind: "webhook", id: match[1] };
  } else if (p.mode === "cron" && p.zone === "UTC") {
    return {
      action: "create",
      kind: "cron",
      expression: p.expression,
      id: d.name.toLowerCase().trim().replaceAll(" ", "-"),
    };
  }
}
export function TriggerInputs({
  files,
  value,
  change,
}: {
  files: SourceFile[];
  value?: TriggerPlan;
  change: (op: TriggerPlan) => void;
}) {
  const { app, preference, components } = useSession().editor;
  const { component } = useSearch({ from: "/_studio" });
  const routes = files.find((f) => f.owners.includes("registration/routes"))!;
  const workflowIds = Object.keys(app.sources!.entries)
    .filter((k) => k.startsWith("workflow/"))
    .map((k) => k.slice(9));
  const drafts = draftScope(preference, components).keys.flatMap(readDrafts);
  let targets: Record<string, string>;
  try {
    targets = JSON.parse(routes.text!);
    if (!targets || typeof targets !== "object") throw Error();
  } catch {
    return <p role="alert">Repair the workflow routes first.</p>;
  }
  function existing(id: string): TriggerPlan {
    const file = files.find((f) => f.owners.includes("trigger/" + id));
    try {
      const { kind, expression } = JSON.parse(file!.text!);
      return { action: "update", id, kind, expression, workflow: targets[id] };
    } catch {
      return { action: "update", id };
    }
  }
  const selected = component?.startsWith("trigger/")
    ? component.slice(8)
    : component?.startsWith("route/") && app.sources?.entries[component]
      ? JSON.parse(component.slice(6))[0]
      : "";
  const fresh: TriggerPlan = { action: "create", id: "", kind: "webhook" };
  const op = value ?? (selected ? existing(selected) : fresh);
  const update = (patch: Partial<TriggerPlan>) => change({ ...op, ...patch });
  const creating = op.action === "create";
  return (
    <div className="portable-fields">
      <p>
        Standalone triggers only. The harness supplies webhook authentication.
        Cron uses six UTC fields with numbers or wildcards.
      </p>
      {drafts.length > 0 && (
        <label>
          Import browser draft
          <NativeSelect
            value=""
            onChange={(e) => {
              const plan = importTrigger(drafts[Number(e.target.value)]);
              if (plan) change(plan);
            }}
          >
            <NativeSelectOption value="" disabled>
              Choose a plan
            </NativeSelectOption>
            {drafts.map((d, i) => (
              <NativeSelectOption
                key={i}
                value={String(i)}
                disabled={!importTrigger(d)}
              >
                {d.name}
                {!importTrigger(d) ? " · unsupported plan" : ""}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
      )}
      <label>
        Operation
        <NativeSelect
          value={op.action}
          onChange={(e) => {
            const action = e.target.value as TriggerPlan["action"];
            change(
              action === "create"
                ? fresh
                : {
                    ...existing(creating ? Object.keys(targets)[0] : op.id),
                    action,
                  },
            );
          }}
        >
          {options(["create", "update", "rename", "retire"])}
        </NativeSelect>
      </label>
      <label>
        Trigger ID
        {creating ? (
          <TextField
            value={op.id}
            onChange={(e) => update({ id: e.target.value })}
          />
        ) : (
          <NativeSelect
            value={op.id}
            onChange={(e) =>
              change({ ...existing(e.target.value), action: op.action })
            }
          >
            {options(Object.keys(targets))}
          </NativeSelect>
        )}
      </label>
      {op.action === "rename" ? (
        <label>
          New ID
          <TextField
            value={op.nextId ?? ""}
            onChange={(e) => update({ nextId: e.target.value })}
          />
        </label>
      ) : op.action === "retire" ? (
        <p>Retirement removes the route and reserves this ID for history.</p>
      ) : (
        <>
          <label>
            Kind
            <NativeSelect
              value={op.kind}
              onChange={(e) =>
                update({ kind: e.target.value as TriggerPlan["kind"] })
              }
            >
              {options(["webhook", "cron"])}
            </NativeSelect>
          </label>
          {op.kind === "cron" ? (
            <label>
              Expression
              <TextField
                placeholder="0 0 9 * * *"
                value={op.expression ?? ""}
                onChange={(e) => update({ expression: e.target.value })}
              />
            </label>
          ) : (
            <code>/v1/webhooks/{op.id}</code>
          )}
          <label>
            Workflow
            <NativeSelect
              value={op.workflow ?? ""}
              onChange={(e) => update({ workflow: e.target.value })}
            >
              <NativeSelectOption disabled value="">
                Select a registered workflow
              </NativeSelectOption>
              {options(workflowIds)}
            </NativeSelect>
          </label>
        </>
      )}
    </div>
  );
}
