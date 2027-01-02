import { Button, StatusBadge } from "@accord360/ui";
import { useEffect, useState } from "react";
import { Wrench } from "lucide-react";
import { api, type Detail, type Rights } from "../../api";
import "./AgentTools.css";

export type Assignment = {
  key: string;
  name: string;
  enabled: boolean;
  description?: string;
};
export function assignment(
  detail: Detail,
  key: string,
  record: Detail,
): Assignment {
  const c = record.component;
  const [agent, name] = JSON.parse(c.id);
  if (
    detail.component.kind !== "agent" ||
    !detail.component.references.includes(key) ||
    agent !== detail.component.id ||
    typeof name !== "string" ||
    !name ||
    key !== "agent-tool/" + JSON.stringify([agent, name]) ||
    c.kind !== "agent-tool" ||
    !c.references.includes("tool/" + name) ||
    typeof c.config.enabled !== "boolean" ||
    record.generation !== detail.generation
  )
    throw Error("Tool assignments changed. Refresh the agent to review them.");
  const description = record.tool_description?.trim();
  return {
    name,
    key,
    enabled: c.config.enabled,
    ...(description && { description }),
  };
}
type Props = {
  detail: Detail;
  rights: Rights;
  blocked: boolean;
  environment: string;
  published: () => Promise<void>;
};
export function AgentTools({
  detail,
  rights,
  blocked,
  environment,
  published,
}: Props) {
  const [rows, setRows] = useState<Assignment[]>();
  const [draft, setDraft] = useState<{ row: Assignment; id: string }>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const writable = rights.edit && rights.preview && rights.publish;
  useEffect(() => {
    let current = true;
    async function read() {
      const keys = detail.component.references.filter((k) =>
        k.startsWith("agent-tool/"),
      );
      const result: Assignment[] = [];
      for (let i = 0; current && i < keys.length; i += 6) {
        const values = await Promise.all(
          keys
            .slice(i, i + 6)
            .map(async (key) =>
              assignment(
                detail,
                key,
                await api<Detail>({ action: "detail", key }),
              ),
            ),
        );
        result.push(...values);
      }
      if (current) setRows(result);
    }
    read().catch(() => {
      if (current)
        setError("Unable to load the current assignments. Refresh this agent.");
    });
    return () => {
      current = false;
    };
  }, [detail]);
  async function change(row: Assignment) {
    if (!writable || busy || blocked || (draft && draft.row.key !== row.key))
      return;
    setError("");
    setBusy(true);
    try {
      if (draft) {
        await api({ action: "publish", id: draft.id });
        setDraft(undefined);
        await published();
      } else {
        const saved = await api<{ id: string }>({
          action: "save",
          key: row.key,
          base: detail.generation,
          config: { enabled: !row.enabled },
        });
        const preview = await api<{
          key: string;
          base: number;
          before: { enabled: boolean };
          after: { enabled: boolean };
        }>({ action: "preview", id: saved.id });
        if (
          preview.key !== row.key ||
          preview.base !== detail.generation ||
          preview.before.enabled !== row.enabled ||
          preview.after.enabled !== !row.enabled
        )
          throw Error("This assignment changed. Refresh before publishing.");
        setDraft({ id: saved.id, row });
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Tool update failed.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="agent-tools" aria-label="Agent tools">
      <h3>Registered tools</h3>
      <p>
        Changes apply to new runs after publication. Existing runs keep their
        configuration.
      </p>
      {error && <p role="alert">{error}</p>}
      {!rows && !error && <p role="status">Loading assignments…</p>}
      {rows?.length === 0 && (
        <p>No tools are registered and visible for this agent.</p>
      )}
      {rows?.map((row) => (
        <div className="panel" key={row.key}>
          <Wrench size={17} />
          <div className="tool-purpose">
            <strong>{row.name}</strong>
            <p>{row.description || "Description unavailable"}</p>
          </div>
          <StatusBadge tone={row.enabled ? "success" : "neutral"}>
            {row.enabled ? "Enabled" : "Disabled"}
          </StatusBadge>
          {writable && (
            <Button
              variant="secondary"
              disabled={busy || blocked || !!draft}
              onClick={() => void change(row)}
            >
              {row.enabled ? "Disable" : "Enable"}
            </Button>
          )}
        </div>
      ))}
      {blocked && <p>Finish pending changes before editing assignments.</p>}
      {draft && (
        <div className="panel" aria-label="Review tool change">
          <strong>
            {draft.row.enabled ? "Disable" : "Enable"} {draft.row.name} for{" "}
            {detail.component.id} in {environment}?
          </strong>
          <Button
            variant="secondary"
            disabled={busy}
            onClick={() => setDraft(undefined)}
          >
            Back
          </Button>
          <Button
            disabled={busy || blocked}
            onClick={() => void change(draft.row)}
          >
            Publish change
          </Button>
        </div>
      )}
    </section>
  );
}
