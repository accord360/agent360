import { useMemo, useState } from "react";
import {
  Button,
  NativeSelect,
  NativeSelectOption,
  TextField,
} from "@accord360/ui";
import { initial, summary, timeZoneOptions, validate, type Plan } from "../../triggerPlans";
import type { Item, Detail } from "../../api";
export type Entry = {
  kind: "webhook" | "cron";
  name: string;
  value?: string;
  url?: string;
  auth?: string;
  plan?: Plan;
};
export type Draft = Entry & { id: string; value: string };
export function readDrafts(key: string): Draft[] {
  try {
    const rows = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(rows)
      ? rows.filter(
          (r) =>
            r &&
            ["webhook", "cron"].includes(r.kind) &&
            ["name", "id", "value"].every((k) => typeof r[k] === "string"),
        )
      : [];
  } catch {
    return [];
  }
}
export type Scope = { keys: string[]; paths: { id: string; path: string }[] };
export function draftScope(preference: string, items: Item[]): Scope {
  const base = JSON.parse(preference.slice("agent360.view.".length)).slice(
    0,
    3,
  );
  const key = (category: string) =>
    "studio.triggers.agent360.view." + JSON.stringify([...base, category]);
  return {
    keys: [
      key("Triggers"),
      ...items
        .filter((i) => i.kind === "workflow")
        .map((i) => key("Workflows") + "." + i.key),
    ],
    paths: items.flatMap((i) =>
      i.kind === "trigger" && i.path ? [{ id: i.key, path: i.path }] : [],
    ),
  };
}
export function TriggerEditor({
  entry,
  drafts,
  save,
  cancel,
  registered,
  scope,
}: {
  entry: Entry & { id?: string };
  drafts: Draft[];
  save: (rows: Draft[], id?: string) => void;
  cancel: () => void;
  registered?: string;
  scope: Scope;
}) {
  const [name, setName] = useState(entry.name);
  const [p, set] = useState<Plan>(
    () => {
      const plan = entry.plan ?? initial(entry.kind, entry.value);
      return plan.kind === "cron" && !plan.zone ? { ...plan, zone: "UTC" } : plan;
    },
  );
  const [error, setError] = useState("");
  const [review, setReview] = useState("");
  const zone = p.kind === "cron" ? p.zone : "";
  const zones = useMemo(() => timeZoneOptions(zone), [zone]);
  function update(field: string, value: string) {
    setError("");
    setReview("");
    set({ ...p, [field]: value });
  }
  function select(label: string, key: string, opts: string[][]) {
    return (
      <label>
        {label}
        <NativeSelect
          aria-label={label}
          value={String(Object.entries(p).find(([k]) => k === key)?.[1])}
          onChange={(e) => update(key, e.target.value)}
        >
          {opts.map(([v, t]) => (
            <NativeSelectOption key={v} value={v}>
              {t}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </label>
    );
  }
  function submit() {
    const id = entry.id ?? crypto.randomUUID();
    const other = drafts.filter((d) => d.id !== id);
    if (
      !registered &&
      (!/^[a-zA-Z0-9][a-zA-Z0-9 _-]{0,63}$/.test(name.trim()) ||
        other.some((d) => d.name.toLowerCase() === name.trim().toLowerCase()))
    )
      return setError(
        "Choose a unique name with letters, numbers, spaces, underscores or hyphens.",
      );
    const occupied = scope.paths
      .filter((r) => r.id !== registered)
      .map((r) => r.path)
      .concat(
        scope.keys
          .flatMap(readDrafts)
          .filter((d) => d.id !== id && d.kind === "webhook")
          .map((d) => d.value),
      );
    const issue = validate(p, occupied);
    if (issue) return setError(issue);
    const plan =
      p.kind === "webhook"
        ? {
            ...p,
            reference: p.auth === "inherit" ? "" : p.reference,
            header: p.auth === "header" ? p.header : "X-API-Key",
          }
        : p;
    const description =
      summary(plan) +
      (plan.kind === "webhook"
        ? " · " +
          plan.auth +
          " " +
          plan.reference +
          " " +
          (plan.auth === "header" ? plan.header : "")
        : "");
    if (registered && review !== description) return setReview(description);
    save(
      [
        ...other,
        { id, kind: p.kind, name: name.trim(), value: summary(plan), plan },
      ],
      id,
    );
  }
  return (
    <form
      className="trigger-form"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <h3>
        {entry.kind === "cron" ? "Schedule" : "Webhook"} · Inactive local draft
      </h3>
      <p>
        Stored in this browser only. No listener, authentication or schedule
        changes will take effect.
      </p>
      {!registered && (
        <label>
          Trigger name
          <TextField value={name} onChange={(e) => setName(e.target.value)} />
        </label>
      )}
      {p.kind === "webhook" ? (
        <>
          <label>
            Webhook path
            <TextField
              value={p.path}
              placeholder="/new-lead"
              onChange={(e) => update("path", e.target.value)}
            />
          </label>
          {select("Authentication", "auth", [
            ["inherit", "Keep server authentication"],
            ["bearer", "Bearer token"],
            ["hmac", "HMAC SHA-256 signature"],
            ["header", "API key header"],
          ])}
          {p.auth === "header" && (
            <label>
              Header name
              <TextField
                value={p.header}
                onChange={(e) => update("header", e.target.value)}
              />
            </label>
          )}
          {p.auth !== "inherit" && (
            <label>
              Secret reference
              <TextField
                autoComplete="off"
                placeholder="env:WEBHOOK_SECRET"
                value={p.reference}
                onChange={(e) => update("reference", e.target.value)}
              />
              <small>
                Environment variable name only. Never paste credentials. Studio
                does not resolve references.
              </small>
            </label>
          )}
        </>
      ) : (
        <>
          {select("Recurrence", "mode", [
            ["daily", "Daily"],
            ["weekly", "Weekly"],
            ["monthly", "Monthly"],
            ["interval", "Fixed interval"],
            ["delay", "Delay after completion"],
            ["cron", "Advanced cron · UTC"],
          ])}
          {p.mode === "cron" ? (
            <label>
              Cron expression
              <TextField
                value={p.expression}
                onChange={(e) => update("expression", e.target.value)}
              />
              <small>
                UTC · second, minute, hour, day, month, weekday (1–7)
              </small>
            </label>
          ) : p.mode === "interval" || p.mode === "delay" ? (
            <>
              <label>
                {p.mode === "delay" ? "Wait" : "Every"}
                <TextField
                  type="number"
                  min={1}
                  max={99999}
                  value={p.amount}
                  onChange={(e) => update("amount", e.target.value)}
                />
              </label>
              {select("Unit", "unit", [
                ["minutes", "Minutes"],
                ["hours", "Hours"],
                ["days", "Days (24 hours)"],
              ])}
              {p.mode === "interval" &&
                select("First run", "first", [
                  ["after", "After one interval"],
                  ["immediate", "At activation"],
                  ["at", "On a date and time"],
                ])}
              {p.mode === "interval" && p.first === "at" && (
                <label>
                  First date and time
                  <TextField
                    type="datetime-local"
                    value={p.anchor}
                    onChange={(e) => update("anchor", e.target.value)}
                  />
                </label>
              )}
            </>
          ) : (
            <>
              {p.mode === "weekly" &&
                select(
                  "Weekday",
                  "day",
                  [
                    "Monday",
                    "Tuesday",
                    "Wednesday",
                    "Thursday",
                    "Friday",
                    "Saturday",
                    "Sunday",
                  ].map((v, i) => [String(i + 1), v]),
                )}
              {p.mode === "monthly" && (
                <label>
                  Day of month
                  <TextField
                    type="number"
                    min={1}
                    max={31}
                    value={p.day}
                    onChange={(e) => update("day", e.target.value)}
                  />
                  <small>Shorter months skip missing dates.</small>
                </label>
              )}
              <label>
                Run at
                <TextField
                  type="time"
                  value={p.time}
                  onChange={(e) => update("time", e.target.value)}
                />
              </label>
            </>
          )}
          {(["daily", "weekly", "monthly"].includes(p.mode) ||
            (p.mode === "interval" && p.first === "at")) && (
            <>
              {select("Time zone", "zone", zones.values.map((id) => [id, id]))}
              {zones.limited && (
                <small>This browser cannot list additional time zones.</small>
              )}
            </>
          )}
          <strong>{summary(p)}</strong>
          <small>
            The runtime evaluates registered UTC cron expressions. Time zones,
            elapsed intervals and completion delays are planning options only.
          </small>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {review && <p>Review inactive draft · {review}</p>}
      <footer>
        <Button type="button" variant="ghost" onClick={cancel}>
          Cancel
        </Button>
        <Button type="submit">
          {registered && !review ? "Review and save" : "Save local draft"}
        </Button>
      </footer>
      {entry.id && (
        <Button
          type="button"
          variant="ghost"
          onClick={() => save(drafts.filter((d) => d.id !== entry.id))}
        >
          Delete draft
        </Button>
      )}
    </form>
  );
}
export function TriggerSettings({
  detail,
  items,
  preference,
  open,
  allowed,
}: {
  detail: Detail;
  items: Item[];
  preference: string;
  open: (key: string) => void;
  allowed: boolean;
}) {
  const c = detail.component,
    key = "trigger/" + c.id,
    scope = draftScope(preference, items);
  const storage = scope.keys[0];
  const [rows, setRows] = useState(() => readDrafts(storage));
  const [editing, edit] = useState(false),
    [error, setError] = useState("");
  const trigger = items.find((i) => i.key === key),
    draft = rows.find((d) => d.id === key);
  const routes = items.filter((i) => i.kind === "route" && i.trigger === key);
  const kind = c.config.kind,
    webhook = kind === "webhook";
  return (
    <section className="trigger-settings">
      <h3>
        Registered ·{" "}
        {kind === "message" ? "User message" : webhook ? "Webhook" : "Schedule"}
      </h3>
      {webhook ? (
        <>
          <pre>POST {trigger?.url ?? "Endpoint unavailable"}</pre>
          <p>Authentication · {trigger?.auth ?? "Server managed"}</p>
        </>
      ) : kind === "cron" ? (
        <pre>{String(c.config.expression)} UTC</pre>
      ) : (
        <p>
          User messages are built-in. Configure chat surfaces under
          Agents.
        </p>
      )}
      <h3>Triggered workflows</h3>
      {!routes.length && <small>No visible bindings</small>}
      {routes.map((r) => (
        <Button key={r.key} variant="secondary" onClick={() => open(r.key)}>
          {r.name}
        </Button>
      ))}
      {error && <p role="alert">{error}</p>}
      {(webhook || kind === "cron") &&
        (editing ? (
          <TriggerEditor
            entry={
              draft ?? {
                name: c.id,
                kind: webhook ? "webhook" : "cron",
                value: webhook ? trigger?.path : String(c.config.expression),
              }
            }
            registered={key}
            drafts={rows}
            scope={scope}
            cancel={() => edit(false)}
            save={(next, id) => {
              try {
                const current = readDrafts(storage);
                if (
                  JSON.stringify(current.find((r) => r.id === key)) !==
                  JSON.stringify(draft)
                )
                  return setError(
                    "Draft changed in another tab. Reload before saving.",
                  );
                const updated = current.filter((r) => r.id !== key);
                if (id)
                  updated.push({ ...next.find((r) => r.id === id)!, id: key });
                localStorage.setItem(storage, JSON.stringify(updated));
                setRows(updated);
                setError("");
                edit(false);
              } catch {
                setError("Browser storage unavailable.");
              }
            }}
          />
        ) : (
          <section>
            {draft && (
              <>
                <h3>Inactive local draft</h3>
                <pre>{draft.value}</pre>
                {draft.plan?.kind === "webhook" && (
                  <p>
                    Authentication ·{" "}
                    {draft.plan.auth === "inherit"
                      ? "Server default"
                      : draft.plan.auth}
                  </p>
                )}
              </>
            )}
            {allowed ? (
              <Button onClick={() => edit(true)}>
                {draft ? "Edit draft" : "Create local draft"}
              </Button>
            ) : (
              <small>Edit access required.</small>
            )}
          </section>
        ))}
    </section>
  );
}
