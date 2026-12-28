import { RegistryChoice } from "./shared/RegistryChoice";
import {
  useThemeAttributes,
  Dialog,
  DialogContent,
  DialogTitle,
} from "@accord360/ui";
import { NativeSelect, NativeSelectOption, Textarea } from "@accord360/ui";
import { useState } from "react";
import { Button, TextField } from "@accord360/ui";
import { FilePenLine } from "lucide-react";
import type { Item } from "../api";
import { TriggerEditor, readDrafts, draftScope, type Draft } from "./workflows/Triggers";
import { stepLibrary } from "../stepLibrary";

type Plan = {
  id: string;
  name: string;
  description: string;
  trigger: string;
  workflow: string;
  agent: string;
  step: string;
};
const empty: Plan = {
  id: "",
  name: "",
  description: "",
  trigger: "",
  workflow: "",
  agent: "",
  step: "",
};
const kinds: Record<string, string> = {
  Agents: "agent",
  Workflows: "workflow",
  Steps: "step",
  Tools: "tool",
  Triggers: "trigger",
  "Triggered Workflows": "route",
};
function read(key: string, snapshot?: string): Plan[] {
  try {
    const rows = JSON.parse(snapshot ?? localStorage.getItem(key) ?? "[]");
    return Array.isArray(rows)
      ? rows.filter(
          (p) => p && Object.keys(empty).every((k) => typeof p[k] === "string"),
        )
      : [];
  } catch {
    return [];
  }
}
export function NewComponent({
  items,
  preference,
  title,
  query,
}: {
  items: Item[];
  preference: string;
  title: string;
  query: string;
}) {
  const theme = useThemeAttributes();
  const [visible, show] = useState(false);
  const kind = kinds[title],
    scope = draftScope(preference, items),
    storage = "studio.create." + preference;
  const [plans, setPlans] = useState(() => read(storage));
  const [plan, setPlan] = useState(empty);
  const [error, fail] = useState("");
  const [trigger, setTrigger] = useState<Partial<Draft>>({});
  const [origin, setOrigin] = useState(scope.keys[0]);
  const [snapshot, setSnapshot] = useState("");
  const [version, reset] = useState(0);
  const triggers = scope.keys.flatMap((key) =>
    readDrafts(key)
      .filter((d) => !d.id.startsWith("trigger/"))
      .map((d) => ({ d, key })),
  );
  function open(p = empty, d?: Draft, key = scope.keys[0]) {
    fail("");
    setPlan(p);
    setTrigger(d ?? {});
    setOrigin(key);
    reset((v) => v + 1);
    try {
      const raw = localStorage.getItem(kind === "trigger" ? key : storage);
      if (kind !== "trigger") {
        const latest = read(storage, raw ?? "[]");
        if (p.id && !latest.some((row) => row.id === p.id)) {
          setPlans(latest);
          return fail("This draft was removed in another tab.");
        }
        setPlans(latest);
        setPlan(latest.find((row) => row.id === p.id) ?? p);
      }
      setSnapshot(raw ?? "");
    } catch {
      return fail("Browser storage unavailable.");
    }
    show(true);
  }
  function write(key: string, rows: unknown[]) {
    try {
      if ((localStorage.getItem(key) ?? "") !== snapshot) {
        fail("Drafts changed in another tab. Reload before saving.");
        return false;
      }
      localStorage.setItem(key, JSON.stringify(rows));
      fail("");
      show(false);
      return true;
    } catch {
      fail("Cannot save to this browser.");
      return false;
    }
  }
  const choices = (type: string) =>
    type === "step"
      ? stepLibrary(items)
          .filter((i) => !i.builtin || i.builtin.available)
          .map((i) =>
            i.builtin
              ? {
                  ...i,
                  name: i.builtin.name + " · Built-in · v" + i.builtin.version,
                }
              : i,
          )
      : items.filter((i) => i.kind === type);
  const options = (type: string) => [
    ...choices(type),
    ...(type === "trigger"
      ? triggers.map(({ d }) => ({
          name: d.name + " (draft)",
          key: "draft/" + d.id,
          id: d.id,
        }))
      : []),
  ];
  const isMessage = items.some(
    (i) => i.key === plan.trigger && i.triggerKind === "message",
  );
  function select(
    type: "trigger" | "workflow" | "agent" | "step",
    label: string,
  ) {
    const list = options(type);
    return (
      <RegistryChoice
        required
        label={label}
        placeholder={
          list.length ? "Select " + type : "No available " + type + "s"
        }
        value={plan[type]}
        change={(value) => setPlan({ ...plan, [type]: value })}
        options={list.map((i) => ({ key: i.key, name: i.name || i.id }))}
      />
    );
  }
  function save() {
    const other = plans.filter((p) => p.id !== plan.id);
    const name = plan.name.trim();
    if (
      !/^[a-zA-Z0-9][a-zA-Z0-9 _-]{0,63}$/.test(name) ||
      [
        ...choices(kind).flatMap((i) => [i.name, i.id]),
        ...other.map((p) => p.name),
      ].some((n) => n?.toLowerCase() === name.toLowerCase())
    )
      return fail(
        "Choose a unique name of up to 64 letters, numbers, spaces, underscores or hyphens.",
      );
    const required: ("trigger" | "workflow" | "agent" | "step")[] = [];
    if (kind === "workflow") required.push("step");
    if (kind === "route") {
      required.push("trigger", "workflow");
      if (isMessage) required.push("agent");
    }
    for (const type of required) {
      const valid =
        type === "trigger" && plan.trigger.startsWith("draft/")
          ? scope.keys.some((key) =>
              readDrafts(key).some((d) => "draft/" + d.id === plan.trigger),
            )
          : choices(type).some((item) => item.key === plan[type]);
      if (!valid) return fail("Choose an available " + type + ".");
    }
    const agent = isMessage ? plan.agent : "";
    if (
      kind === "route" &&
      (other.some((p) => p.trigger === plan.trigger && p.agent === agent) ||
        items.some(
          (i) =>
            i.kind === "route" &&
            i.trigger === plan.trigger &&
            (!agent ||
              i.references?.includes(agent) ||
              i.id === JSON.stringify([plan.trigger.slice(8), agent.slice(6)])),
        ))
    )
      return fail("This trigger and target already have a binding.");
    if (kind !== "route" && !plan.description.trim())
      return fail("Enter a description.");
    const rows = [
      ...other,
      { ...plan, name, agent, id: plan.id || crypto.randomUUID() },
    ];
    if (write(storage, rows)) setPlans(rows);
  }
  const match = (s: string) =>
    s.toLowerCase().includes(query.trim().toLowerCase());
  const existing =
    kind === "trigger"
      ? triggers
          .filter(({ d }) => match(d.name))
          .map(({ d, key }) => (
            <Button
              key={d.id}
              variant="secondary"
              onClick={() => open(empty, d, key)}
            >
              {d.name} · {d.kind}
            </Button>
          ))
      : plans
          .filter((p) => match(p.name))
          .map((p) => (
            <Button key={p.id} variant="secondary" onClick={() => open(p)}>
              {p.name}
            </Button>
          ));
  return (
    <>
      <Button variant="secondary" onClick={() => open()}>
        <FilePenLine size={16} />
        New local draft
      </Button>
      {!visible && error && <p role="alert">{error}</p>}
      {existing.length > 0 && (
        <div className="local-plans">
          <small>Local drafts · Inactive</small>
          {existing}
        </div>
      )}
      <Dialog
        open={visible}
        onOpenChange={(next) => {
          if (!next) fail("");
          show(next);
        }}
      >
        <DialogContent
          {...theme}
          className={theme.className + " create-dialog"}
          aria-describedby={undefined}
        >
          <DialogTitle>
            {plan.id || trigger.id ? "Edit" : "New"}{" "}
            {kind === "route" ? "triggered workflow" : kind} draft
          </DialogTitle>
          {kind === "trigger" ? (
            <>
              {!trigger.id && (
                <label>
                  Trigger type
                  <NativeSelect
                    value={trigger.kind ?? "webhook"}
                    onChange={(e) =>
                      setTrigger({ kind: e.target.value as Draft["kind"] })
                    }
                  >
                    <NativeSelectOption value="webhook">
                      Webhook
                    </NativeSelectOption>
                    <NativeSelectOption value="cron">
                      Schedule
                    </NativeSelectOption>
                  </NativeSelect>
                </label>
              )}
              <TriggerEditor
                key={version + (trigger.kind ?? "webhook")}
                scope={scope}
                entry={{ name: "", kind: "webhook", ...trigger }}
                drafts={readDrafts(origin)}
                cancel={() => show(false)}
                save={(rows, id) => {
                  const added = rows.find((d) => d.id === id);
                  if (
                    added &&
                    [
                      ...choices("trigger").flatMap((i) => [i.id, i.name]),
                      ...triggers
                        .filter(({ d }) => d.id !== id)
                        .map(({ d }) => d.name),
                    ].some((n) => n?.toLowerCase() === added.name.toLowerCase())
                  )
                    return fail("Trigger name already in use.");
                  if (write(origin, rows)) reset((v) => v + 1);
                }}
              />
            </>
          ) : (
            <form
              className="trigger-form"
              onSubmit={(e) => {
                e.preventDefault();
                save();
              }}
            >
              <p>
                Inactive draft in this browser. Registration in application code
                is required to run it. Keep secrets out of drafts.
              </p>
              <label>
                Name
                <TextField
                  required
                  maxLength={64}
                  value={plan.name}
                  onChange={(e) => setPlan({ ...plan, name: e.target.value })}
                />
              </label>
              {kind === "route" ? (
                <>
                  {select("trigger", "Trigger")}
                  {isMessage && select("agent", "Target agent")}
                  {select("workflow", "Workflow")}
                </>
              ) : (
                <>
                  {kind === "workflow" && select("step", "Starting step")}
                  <label>
                    {kind === "agent" ? "System instructions" : "Description"}
                    <Textarea
                      required
                      rows={5}
                      maxLength={16000}
                      value={plan.description}
                      onChange={(e) =>
                        setPlan({ ...plan, description: e.target.value })
                      }
                    />
                  </label>
                </>
              )}
              <footer>
                <Button
                  type="button"
                  variant="ghost"
                  onClick={() => {
                    fail("");
                    show(false);
                  }}
                >
                  Cancel
                </Button>
                <Button type="submit">Save local draft</Button>
                {plan.id && (
                  <Button
                    type="button"
                    variant="ghost"
                    onClick={() => {
                      const rest = plans.filter((p) => p.id !== plan.id);
                      if (write(storage, rest)) setPlans(rest);
                    }}
                  >
                    Delete draft
                  </Button>
                )}
              </footer>
            </form>
          )}
          {error && <p role="alert">{error}</p>}
        </DialogContent>
      </Dialog>
    </>
  );
}
