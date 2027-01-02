import { Button, Checkbox, TextField } from "@accord360/ui";
import { useEffect, useState } from "react";
import { api, type Detail } from "../../api";
import type { Checkout, LocalResult } from "../../api/checkout";
import { schemaIssue } from "../../schemaRules";
import { SchemaField } from "../shared/SchemaField";
import { Changes } from "../source/SourceEditor";
import { ModelSelector } from "./ModelSelector";
import "./LinkedSettings.css";

type Settings = NonNullable<Checkout["agentSettings"]>[string];
type Review = {
  ticket: string;
  diff: NonNullable<LocalResult["diff"]>;
  config: ReturnType<typeof proposal>;
};

function proposal(
  checkout: Checkout,
  values: Settings["values"],
  model: string,
) {
  return { base: checkout.identity, values, model };
}

export function settingsReason(checkout?: Checkout) {
  if (!checkout)
    return "Connect a local source writer with author access to review agent settings.";
  if (!checkout.settingsGranted)
    return `Settings are read only on ${checkout.branch ?? "this checkout"}. Ask the host to grant agent settings access for this branch.`;
  if (checkout.sourceCurrent === false)
    return "The checkout differs from the running build. Rebuild the harness and refresh Studio before editing.";
  return "Studio could not verify an editable SDK declaration for this agent. Inspect its Source tab.";
}

export function LinkedSettings({
  checkout,
  initial,
  detail,
  setDirty,
  applied,
}: {
  checkout: Checkout;
  initial: Settings;
  detail: Detail;
  setDirty: (dirty: boolean) => void;
  applied: () => void;
}) {
  const [values, setValues] = useState(initial.values);
  const [model, setModel] = useState(initial.model);
  const [review, setReview] = useState<Review>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const dirty =
    !saved &&
    (JSON.stringify(values) !== JSON.stringify(initial.values) ||
      model !== initial.model);
  useEffect(() => {
    setDirty(dirty);
    return () => setDirty(false);
  }, [dirty, setDirty]);
  const key = "studio/settings/" + detail.component.id;
  const profiles = detail.profiles?.eligible ?? [];
  const selected = profiles.find((p) => p.key === model);
  const ceiling = detail.reviewed?.active?.effective_limit ?? detail.reviewed?.effective_limit;
  const min = initial.limits?.minimum ?? 1;
  const max = initial.limits?.maximum;
  const valid =
    values.name.trim().length > 0 &&
    values.name === values.name.trim() &&
    (!initial.limits ||
      (Number.isInteger(values.max_model_calls) &&
        Number(values.max_model_calls) >= min &&
        (max == null || Number(values.max_model_calls) <= max))) &&
    !["input_schema", "output_schema"].some((k) =>
      schemaIssue(values[k] ?? null, true),
    );
  function change(key: string, value: unknown) {
    setValues((old) => ({ ...old, [key]: value }));
    setError("");
    setReview(undefined);
  }

  async function submit() {
    setBusy(true);
    setError("");
    try {
      if (review) {
        const result = await api<{ saved: boolean }>({
          action: "git-apply",
          key,
          ticket: review.ticket,
          config: review.config,
        });
        if (!result.saved) throw Error();
        setSaved(true);
        setDirty(false);
        applied();
      } else {
        const config = proposal(checkout, values, model);
        const result = await api<LocalResult>({
          action: "git-review",
          key,
          config,
        });
        if (
          !result.ticket ||
          !result.diff?.length ||
          result.context.identity !== checkout.identity ||
          result.diff.some((f) => f.text == null || f.next == null)
        )
          throw Error();
        setReview({ ticket: result.ticket, diff: result.diff, config });
      }
    } catch {
      setReview(undefined);
      setError(
        review
          ? "Apply was not confirmed. Check the checkout for changes, then refresh and review again."
          : "Studio could not prepare a diff. Check the settings and branch grant, then refresh if the source changed.",
      );
    } finally {
      setBusy(false);
    }
  }

  if (saved)
    return (
      <p role="status">
        Applied to the checkout. Rebuild the harness to use the new settings.
      </p>
    );
  return (
    <section className="linked-settings" aria-label="Agent source settings">
      <header className="agent-general">
        <h3>{review ? "Review changes" : "General settings"}</h3>
        <small>
          {checkout.repository} · {checkout.branch} ·{" "}
          <code>{checkout.commit.slice(0, 12)}</code>
        </small>
      </header>
      {review ? (
        <>
          {review.diff.map((f) => (
            <div key={f.path} className="source-editor">
              <code>{f.path}</code>
              <Changes original={f.text!} next={f.next!} />
            </div>
          ))}
          <p>
            Apply writes these files to your local checkout. The running agent
            stays unchanged until you rebuild the harness.
          </p>
        </>
      ) : (
        <>
          <div className="linked-fields">
            <label>
              Display name
              <TextField
                value={values.name}
                maxLength={128}
                disabled={busy}
                onChange={(e) => change("name", e.target.value)}
              />
            </label>
            {initial.limits && (
              <label>
                Max model calls
                <TextField
                  type="number"
                  min={min}
                  max={max}
                  value={values.max_model_calls ?? ""}
                  disabled={busy}
                  onChange={(e) =>
                    change(
                      "max_model_calls",
                      e.target.value === "" ? null : Number(e.target.value),
                    )
                  }
                />
                <small>
                  Source range {min}–{max}. Provider limits still apply.
                  {ceiling != null && <> Running environment ceiling: {ceiling} calls.
                    Changing the source maximum cannot raise this ceiling.</>}
                </small>
              </label>
            )}
          </div>
          {profiles.length > 0 && (
            <div className="agent-model">
              <label>
                Model
                <ModelSelector
                  label="Model"
                  profiles={detail.profiles}
                  model={selected?.value ?? model}
                  choices={profiles.map((p) => p.value)}
                  disabled={busy}
                  select={(value) => {
                    const profile = profiles.find((p) => p.value === value);
                    if (profile) {
                      setModel(profile.key);
                      setReview(undefined);
                      setError("");
                    }
                  }}
                />
              </label>
            </div>
          )}
          {typeof values.internal === "boolean" && (
            <div className="agent-exposure">
              <label>
                <Checkbox
                  checked={values.internal}
                  disabled={busy}
                  onCheckedChange={(value) =>
                    change("internal", value === true)
                  }
                />{" "}
                Internal
              </label>
              <small>
                Internal agents accept authorized workflow calls and block
                surface messages.
              </small>
            </div>
          )}
          {"input_schema" in values && (
            <details>
              <summary>Input and output schemas</summary>
              {["input_schema", "output_schema"].map((k) => (
                <SchemaField
                  key={k}
                  name={k}
                  local
                  disabled={busy}
                  value={values[k]}
                  change={(v) => change(k, v)}
                />
              ))}
            </details>
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
      <footer>
        <small>
          {review
            ? "Review expires in two minutes."
            : "Review the diff before applying local changes."}
        </small>
        {review && (
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => setReview(undefined)}
          >
            Back to editing
          </Button>
        )}
        {dirty && (
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => {
              setValues(initial.values);
              setModel(initial.model);
              setReview(undefined);
              setError("");
            }}
          >
            Cancel
          </Button>
        )}
        <Button disabled={busy || !dirty || !valid} onClick={submit}>
          {busy ? "Working…" : review ? "Apply locally" : "Review diff"}
        </Button>
      </footer>
    </section>
  );
}
