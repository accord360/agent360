import { useState, useEffect } from "react";
import { Button } from "@accord360/ui";
import { History, RotateCcw } from "lucide-react";
import { api, type Rights, type Config } from "../../api";
type Revision = {
  generation: number;
  release: string;
  complete: boolean;
  config: Record<string, Config>;
};
function fieldLabel(key: string, field: string) {
  const [kind, ...parts] = key.split("/");
  const name = parts.join("/");
  if (kind === "agent")
    return field === "name" ? "Display name" : field.replaceAll("_", " ");
  if (kind === "model") return "Model";
  if (kind === "prompt") return "System instructions";
  if (["surface-option", "binding", "agent-tool"].includes(kind)) {
    const [, target] = JSON.parse(name);
    return (
      (kind === "agent-tool" ? "Tool" : "Surface") +
      " · " +
      target +
      " · " +
      field
    );
  }
  return kind + " · " + field.replaceAll("_", " ");
}
function fields(rev: Revision) {
  return Object.entries(rev.config).flatMap(([k, c]) =>
    Object.entries(c).map(
      ([f, v]) =>
        [
          fieldLabel(k, f),
          v === null
            ? "Unassigned"
            : typeof v === "string"
              ? v
              : JSON.stringify(v, null, 2),
        ] as const,
    ),
  );
}
export function AgentVersions({
  agent,
  base,
  rights,
  blocked,
  environment,
  publish,
}: {
  agent: string;
  base: number;
  rights: Rights;
  blocked: boolean;
  environment: string;
  publish: (source: number) => void;
}) {
  const [versions, setVersions] = useState<Revision[]>();
  const [error, setError] = useState("");
  const [review, setReview] = useState<number>();
  useEffect(() => {
    let mounted = true;
    api<{ versions: Revision[] }>({ action: "agent-history", id: agent })
      .then((data) => {
        if (mounted) setVersions(data.versions);
      })
      .catch((e) => {
        if (mounted) setError(e.message);
      });
    return () => {
      mounted = false;
    };
  }, [agent, base]);
  if (error) return <p role="alert">{error}</p>;
  if (!versions) return <p>Loading versions…</p>;
  if (!versions.length) return <p>No persisted agent versions available.</p>;
  const active = versions[0];
  if (active.generation > base)
    return (
      <p role="alert">A newer version is active. Refresh before reviewing.</p>
    );
  const current = new Map(fields(active));
  return (
    <div className="agent-history">
      <h3>Agent versions</h3>
      <p>
        Published settings for this agent. Restoring creates a new version in{" "}
        {environment}.
      </p>
      {versions.map((v, i) => {
        const rows = fields(v);
        const prior = versions[i + 1];
        const previous = prior ? new Map(fields(prior)) : undefined;
        const changes = rows
          .filter(([k, val]) => previous?.get(k) !== val)
          .map(([k]) => k);
        if (previous)
          for (const key of previous.keys())
            if (!rows.some(([k]) => k === key)) changes.push(key);
        const changed =
          rows.some(([k, val]) => current.get(k) !== val) ||
          current.size !== rows.length;
        const canRestore =
          i > 0 &&
          changed &&
          rights.edit &&
          rights.preview &&
          rights.publish &&
          v.complete &&
          active.complete;
        return (
          <details
            key={v.generation}
            open={review === v.generation || undefined}
          >
            <summary>
              <History size={16} />
              <b>Generation {v.generation}</b>
              {!i && <span className="environment">Active</span>}
              <span>{prior ? changes.join(", ") : "First recorded state"}</span>
            </summary>
            <small>{v.release}</small>
            {!v.complete && (
              <p>Some settings are hidden by your access permissions.</p>
            )}
            {rows.map(([k, val]) => (
              <div className="version-field" key={k}>
                <b>{k}</b>
                {review === v.generation && val !== current.get(k) ? (
                  <div className="diff">
                    <div>
                      <small>Active</small>
                      <pre>{current.get(k) ?? "Absent"}</pre>
                    </div>
                    <div>
                      <small>Restore</small>
                      <pre>{val}</pre>
                    </div>
                  </div>
                ) : (
                  <pre>{val}</pre>
                )}
              </div>
            ))}
            {canRestore && (
              <footer>
                {review === v.generation ? (
                  <>
                    <Button
                      variant="ghost"
                      disabled={blocked}
                      onClick={() => setReview(undefined)}
                    >
                      Cancel
                    </Button>
                    <Button
                      disabled={blocked}
                      onClick={() => publish(v.generation)}
                    >
                      Publish restore to {environment}
                    </Button>
                  </>
                ) : (
                  <Button
                    variant="secondary"
                    disabled={blocked}
                    onClick={() => setReview(v.generation)}
                  >
                    <RotateCcw size={14} />
                    Restore version
                  </Button>
                )}
              </footer>
            )}
          </details>
        );
      })}
    </div>
  );
}
