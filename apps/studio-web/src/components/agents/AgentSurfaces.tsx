import { Sync } from "../source/Sync";
import { useState } from "react";
import {
  Button,
  NativeSelect,
  NativeSelectOption,
  StatusBadge,
} from "@accord360/ui";
import { Globe, Hash, Plus, Radio } from "lucide-react";
import { api, type Detail, type Rights } from "../../api";

type Props = {
  detail: Detail;
  rights: Rights;
  blocked: boolean;
  environment: string;
  published: () => Promise<void>;
};

export function AgentSurfaces({
  detail,
  rights,
  blocked,
  environment,
  published,
}: Props) {
  const rows = detail.destinations ?? [];
  const attached = rows.filter((d) => d.attached);
  const available = rows.filter((d) => !d.attached);
  const [key, setKey] = useState("");
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const selected = rows.find((d) => d.key === key);
  const reason =
    detail.component.config.internal === true
      ? "Internal agent. Existing connections are inactive. Change exposure in Settings to allow messages."
      : !rights.edit || !rights.preview || !rights.publish
        ? "Changing connections requires edit, preview and publish access on a writable server."
        : blocked
          ? "Finish your other changes before changing connections."
          : "";
  const unavailable =
    reason ||
    (!available.length
      ? "No additional surfaces are authorized for this agent."
      : "");
  const operation = selected?.attached
    ? selected.enabled
      ? "Disable"
      : "Enable"
    : "Attach";
  async function submit() {
    if (!selected || busy || reason) return;
    setBusy(true);
    setError("");
    try {
      if (draft) {
        await api({ action: "publish", id: draft });
        setDraft("");
        setKey("");
        await published();
      } else {
        const config = {
          ...(selected.attached ? { enabled: !selected.enabled } : {}),
          ...(selected.key.startsWith("surface-option/")
            ? { destination: selected.name }
            : {}),
        };
        const saved = await api<{ id: string }>({
          action: "save",
          base: detail.generation,
          key: selected.key,
          config,
        });
        const preview = await api<{
          key: string;
          base: number;
          after: { destination?: string; enabled?: boolean };
        }>({ action: "preview", id: saved.id });
        if (
          preview.key !== selected.key ||
          preview.base !== detail.generation ||
          preview.after.destination !== config.destination ||
          preview.after.enabled !== config.enabled
        )
          throw Error("The destination changed. Reload and review again.");
        setDraft(saved.id);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Surface update failed.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="agent-surfaces" aria-label="Agent surfaces">
      <div className="surface-head">
        <h3>Connected surfaces</h3>
        {!selected && (
          <Button
            variant="secondary"
            disabled={!!unavailable || busy}
            onClick={() => setKey(available[0].key)}
          >
            <Plus size={15} />
            Add surface
          </Button>
        )}
      </div>
      <div className="attached">
        {attached.map((row) => {
          const Icon =
            row.name === "web" ? Globe : row.name === "slack" ? Hash : Radio;
          return (
            <span key={row.key}>
              <Icon size={16} />
              <span className="destination-name">{row.name}</span>
              <StatusBadge tone={row.enabled ? "success" : "neutral"}>
                {detail.component.config.internal
                  ? "Inactive"
                  : row.enabled
                    ? "Enabled"
                    : "Disabled"}
              </StatusBadge>
              <Button
                variant="ghost"
                disabled={!!reason || busy || !!selected}
                aria-label={(row.enabled ? "Disable " : "Enable ") + row.name}
                onClick={() => {
                  setKey(row.key);
                  setError("");
                }}
              >
                {row.enabled ? "Disable" : "Enable"}
              </Button>
            </span>
          );
        })}
        {!attached.length && <small>No surfaces attached.</small>}
      </div>
      {rights.source_sync &&
        !selected &&
        attached.map((row) => (
          <Sync
            key={row.key + detail.generation}
            component={row.key}
            generation={detail.generation}
          />
        ))}
      {unavailable && !selected && <small>{unavailable}</small>}
      {selected && (
        <div className="surface-review">
          {draft || selected.attached ? (
            <p>
              {operation} <strong>{selected.name}</strong>{" "}
              {selected.attached ? "for" : "on"}{" "}
              <strong>{detail.component.id}</strong> in{" "}
              <strong>{environment}</strong>?{" "}
              {selected.enabled
                ? "New messages from this surface will no longer reach this agent."
                : "New messages on this surface will reach the agent. Conversations stay separate."}
            </p>
          ) : (
            <label>
              Available surface
              <NativeSelect
                aria-label="Available surface"
                value={key}
                disabled={busy}
                onChange={(e) => setKey(e.currentTarget.value)}
              >
                {available.map((d) => (
                  <NativeSelectOption key={d.key} value={d.key}>
                    {d.name}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </label>
          )}
          <div>
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => {
                setDraft("");
                setKey("");
                setError("");
              }}
            >
              Cancel
            </Button>
            <Button onClick={submit} disabled={busy || !!reason} loading={busy}>
              {draft
                ? "Publish surface"
                : selected.attached
                  ? "Review change"
                  : "Review addition"}
            </Button>
          </div>
        </div>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
