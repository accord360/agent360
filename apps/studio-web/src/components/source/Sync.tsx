import { Button, NativeSelect, NativeSelectOption } from "@accord360/ui";
import { useState } from "react";
import { api, type Version, type Detail } from "../../api";
type Diff = {
  baseline: string;
  ticket: string;
  file: string;
  before: string;
  after: string;
};
export function Sync({
  component,
  generation,
  id,
}: {
  component: string;
  generation: number;
  id?: string;
}) {
  const [change, setChange] = useState<Diff>();
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const [options, setOptions] = useState<{
    fields: string[];
    versions: Version[];
  }>();
  const [revision, setRevision] = useState<number>();
  const [fields, setFields] = useState<string[]>([]);
  async function choose() {
    setBusy(true);
    setMessage("");
    try {
      const detail = await api<Detail>({ action: "detail", key: component });
      const versions = id
        ? []
        : (
            await api<{ versions: Version[] }>({
              action: "history",
              key: component,
            })
          ).versions;
      const available = Object.keys(detail.component.config).filter(
        (f) => !component.startsWith("prompt/") || f === "text",
      );
      setOptions({ fields: available, versions });
      setFields(available);
      setRevision(undefined);
    } catch (e) {
      setMessage(e instanceof Error ? e.message : "Unable to load revisions");
    } finally {
      setBusy(false);
    }
  }
  async function sync() {
    setBusy(true);
    setMessage("");
    try {
      const args = {
        base: generation,
        key: component,
        id,
        config: { revision, fields },
      };
      if (!change)
        setChange(await api<Diff>({ action: "sync-preview", ...args }));
      else {
        await api({ action: "sync-apply", ticket: change.ticket, ...args });
        setChange(undefined);
        setOptions(undefined);
        setMessage("Source updated. Review the Git diff and rebuild the app.");
      }
    } catch (e) {
      setChange(undefined);
      setMessage(e instanceof Error ? e.message : "Sync failed");
    } finally {
      setBusy(false);
    }
  }
  return (
    <section>
      <h3>{component}</h3>
      <small>
        {id ? "Reviewed draft based on" : "Active configuration at"} generation{" "}
        {generation}
      </small>
      {options && (
        <fieldset disabled={busy || !!change}>
          {!id && (
            <NativeSelect
              aria-label="Source revision"
              value={revision ?? ""}
              onChange={(e) => {
                const selected = options.versions.find(
                  (v) => String(v.revision) === e.target.value,
                );
                setRevision(selected?.revision);
                setFields(
                  options.fields.filter(
                    (f) =>
                      !selected || Object.hasOwn(selected.descriptor.config, f),
                  ),
                );
              }}
            >
              <NativeSelectOption value="">
                Active configuration
              </NativeSelectOption>
              {options.versions.map((v) => (
                <NativeSelectOption key={v.revision} value={v.revision}>
                  Revision {v.revision} · {v.origin}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          )}
          {options.fields
            .filter(
              (f) =>
                revision === undefined ||
                options.versions.some(
                  (v) =>
                    v.revision === revision &&
                    Object.hasOwn(v.descriptor.config, f),
                ),
            )
            .map((f) => (
              <label key={f}>
                <input
                  type="checkbox"
                  checked={fields.includes(f)}
                  onChange={(e) =>
                    setFields(
                      e.target.checked
                        ? [...fields, f]
                        : fields.filter((x) => x !== f),
                    )
                  }
                />{" "}
                {f}
              </label>
            ))}
        </fieldset>
      )}
      {change && (
        <>
          <h3>{change.file}</h3>
          <details>
            <summary>Developer baseline</summary>
            <pre>{change.baseline}</pre>
          </details>
          <p>
            {change.before === change.after
              ? "Source matches"
              : "Source differs"}{" "}
            · Source →{" "}
            {id
              ? "draft"
              : revision !== undefined
                ? "revision " + revision
                : "active"}
          </p>
          <div className="diff">
            <pre>{change.before}</pre>
            <pre>{change.after}</pre>
          </div>
        </>
      )}
      {message && <p>{message}</p>}
      <Button
        loading={busy}
        disabled={
          (!!options && !fields.length) ||
          (!!change && change.before === change.after)
        }
        variant="secondary"
        onClick={options ? sync : choose}
      >
        {change
          ? change.before === change.after
            ? "Already in sync"
            : "Confirm file update"
          : options
            ? "Preview file update"
            : "Sync to code"}
      </Button>
      {options && (
        <Button
          variant="ghost"
          disabled={busy}
          onClick={() => {
            setChange(undefined);
            setOptions(undefined);
          }}
        >
          Cancel
        </Button>
      )}
    </section>
  );
}
