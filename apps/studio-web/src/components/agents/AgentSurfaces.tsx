import { Sync } from "../source/Sync";
import { useState } from "react";
import { Button, StatusBadge } from "@accord360/ui";
import { api, type App, type Detail, type Rights } from "../../api";
import { creationInventory, surfaceBinding } from "../../api/creation";
import { title } from "../../triggeredWorkflows";
import { SurfaceChoices, SurfaceName } from "./SurfaceChoices";
import { SurfaceSetup } from "./SurfaceSetup";

type Props = {
  sources?: App["sources"];
  detail: Detail;
  rights: Rights;
  blocked: boolean;
  environment: string;
  published: () => Promise<void>;
};

function SourceSurfaces({ sources, detail }: {
  sources: NonNullable<App["sources"]>;
  detail: Detail;
}) {
  const inventory = creationInventory(sources.entries);
  const options = Object.keys(inventory)
    .filter((key) => key.startsWith("surface/"))
    .map((key) => key.slice("surface/".length))
    .sort();
  const [ids, setIds] = useState(() => (detail.destinations ?? [])
    .filter((row) => row.attached)
    .map((row) => row.name));
  const [copied, setCopied] = useState("");
  const agent = inventory["agent/" + detail.component.id];
  if (!agent?.endsWith(".rs")) return null;
  let snippet = "";
  try {
    if (ids.length) snippet = surfaceBinding(ids, inventory);
  } catch {
    return <p>Review custom surface registrations in the agent source.</p>;
  }
  return (
    <details className="surface-source">
      <summary>Review Rust configuration</summary>
      <SurfaceChoices
        options={options}
        selected={ids}
        change={(next) => { setIds(next); setCopied(""); }}
      />
      {snippet ? (
        <>
          <p>Use this channel list in <code>{agent}</code> for developer review.</p>
          <pre>{snippet}</pre>
          <Button
            variant="secondary"
            size="sm"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(snippet);
                setCopied("Copied");
              } catch {
                setCopied("Select the code above to copy it.");
              }
            }}
          >
            Copy Rust
          </Button>
          {copied && <small role="status"> {copied}</small>}
          <p>Keep the agent’s message workflow or register one with <code>.on_message(...)</code>.</p>
        </>
      ) : (
        <p>For an internal agent, remove the channel list and inbound message route together in source.</p>
      )}
      <p>This preview leaves the checkout and running agent unchanged. Review and rebuild the project to activate changes.</p>
    </details>
  );
}

export function AgentSurfaces({
  sources,
  detail,
  rights,
  blocked,
  environment,
  published,
}: Props) {
  const rows = detail.destinations ?? [];
  const attached = rows.filter((d) => d.attached);
  const available = rows.filter((d) => !d.attached);
  const [setup, setSetup] = useState("");
  const configuring = attached.find((row) => row.key === setup);
  const [key, setKey] = useState("");
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const selected = rows.find((d) => d.key === key);
  const reason = rights.linked
    ? "Add or remove surface bindings through source review."
    : detail.component.config.internal === true
      ? "Internal agent. Change exposure in Settings to allow surface messages."
      : !rights.edit || !rights.preview || !rights.publish
        ? "Changing surfaces requires edit, preview and publish access."
        : blocked
          ? "Finish your other changes before changing surfaces."
          : "";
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
        <h3>Registered surfaces</h3>
      </div>
      <div className="attached">
        {[...attached, ...available].map((row) => {
          const active = row.attached && row.enabled && !detail.component.config.internal;
          const action = !row.attached ? "Add" : row.enabled ? "Disable" : "Enable";
          return (
            <span key={row.key}>
              <SurfaceName id={row.name} />
              <StatusBadge tone={active ? "success" : "neutral"}>
                {!row.attached ? "Available" : detail.component.config.internal
                  ? "Inactive" : row.enabled ? "Enabled" : "Disabled"}
              </StatusBadge>
              {row.attached && (
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={busy || !!selected}
                  aria-expanded={setup === row.key}
                  aria-label={(setup === row.key ? "Close " : "Configure ") + title(row.name)}
                  onClick={() => setSetup(setup === row.key ? "" : row.key)}
                >
                  {setup === row.key ? "Close" : "Configure"}
                </Button>
              )}
              {!rights.linked && (
                <Button
                  variant="ghost"
                  disabled={!!reason || busy || !!selected || !!configuring}
                  aria-label={action + " " + title(row.name)}
                  onClick={() => {
                    setKey(row.key);
                    setError("");
                  }}
                >
                  {action}
                </Button>
              )}
            </span>
          );
        })}
        {!rows.length && <small>No surfaces are authorized for this agent.</small>}
      </div>
      {configuring && (
        <SurfaceSetup
          key={configuring.key}
          agent={detail.component.id}
          surface={configuring.name}
          generation={detail.generation}
          blocked={blocked}
        />
      )}
      {reason && <small>{reason}</small>}
      {rights.linked && rights.full_catalog && rights.read && sources && (
        <SourceSurfaces sources={sources} detail={detail} />
      )}
      {rights.source_sync &&
        !selected &&
        attached.map((row) => (
          <Sync
            key={row.key + detail.generation}
            component={row.key}
            generation={detail.generation}
          />
        ))}
      {selected && (
        <div className="surface-review">
          <p>
            {operation} <strong>{title(selected.name)}</strong> for{" "}
            <strong>{detail.component.id}</strong> in{" "}
            <strong>{environment}</strong>?{" "}
            {selected.attached && selected.enabled
              ? "New messages from this surface will stop reaching this agent."
              : "New messages can reach the agent through the configured transport."}
          </p>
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
