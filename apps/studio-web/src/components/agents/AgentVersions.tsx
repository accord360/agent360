import { useState, useEffect } from "react";
import { compareFields } from "../../comparison";
import { Button, NativeSelect, NativeSelectOption } from "@accord360/ui";
import { History, RotateCcw } from "lucide-react";
import { api, type Rights, type Config } from "../../api";
type Revision = {
  author?: string;
  published_by_viewer?: boolean;
  published_ms?: number;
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
const display = (value: unknown) =>
  value === undefined
    ? "Absent"
    : value === null
      ? "Unassigned"
      : typeof value === "string"
        ? value
        : JSON.stringify(value, null, 2);

function differences(from: Revision, to: Revision) {
  return compareFields(
    from.config,
    to.config,
    from.complete && to.complete,
  ).filter((row) => row.change);
}

export function VersionDiff({ from, to }: { from: Revision; to: Revision }) {
  const changes = differences(from, to);
  return (
    <section aria-label="Version differences">
      <h4>
        Generation {from.generation} → {to.generation}
      </h4>
      <p>
        From {from.release} · {attribution(from)}
      </p>
      <p>
        To {to.release} · {attribution(to)}
      </p>
      {(!from.complete || !to.complete) && (
        <p>
          Partial comparison. Only settings visible in both versions are
          compared.
        </p>
      )}
      {!changes.length && <p>No visible differences.</p>}
      {changes.map(({ key, field, before, after, change }) => (
        <div className="version-field" key={JSON.stringify([key, field])}>
          <strong>
            {change} · {fieldLabel(key, field)}
          </strong>
          <div className="diff">
            <div>
              <small>From · {from.generation}</small>
              <pre>{display(before)}</pre>
            </div>
            <div>
              <small>To · {to.generation}</small>
              <pre>{display(after)}</pre>
            </div>
          </div>
        </div>
      ))}
    </section>
  );
}

export function attribution(v: Revision) {
  const date =
    typeof v.published_ms === "number" ? new Date(v.published_ms) : undefined;
  return [
    v.author?.trim() ||
      (v.published_by_viewer ? "Published by you" : "Author unavailable"),
    date && Number.isFinite(date.getTime())
      ? date.toLocaleString()
      : "Publication time unavailable",
  ].join(" · ");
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
  const [from, setFrom] = useState(0);
  const [to, setTo] = useState(1);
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
  function picker(label: string, index: number, select: (i: number) => void) {
    return (
      <label>
        {label}
        <NativeSelect
          value={String(index)}
          onChange={(e) => select(Number(e.target.value))}
        >
          {versions?.map((v, i) => (
            <NativeSelectOption key={v.generation} value={String(i)}>
              Generation {v.generation}
              {i === 0 ? " (active)" : ""}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </label>
    );
  }
  return (
    <div className="agent-history">
      <h3>Agent versions</h3>
      <p>
        Published settings for this agent. Restoring creates a new version in{" "}
        {environment}.
      </p>
      {versions.length > 1 && review === undefined && (
        <>
          <div className="version-pickers">
            {picker("Compare from", from, setFrom)}
            {picker("Compare to", to, setTo)}
          </div>
          <VersionDiff from={versions[from]} to={versions[to]} />
        </>
      )}
      {blocked && <p>Finish pending changes before restoring a version.</p>}
      {versions.map((v, i) => {
        const prior = versions[i + 1];
        const changes = prior
          ? differences(prior, v).map((row) => fieldLabel(row.key, row.field))
          : [];
        const changed = differences(active, v).length > 0;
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
            onToggle={(event) => {
              if (!event.currentTarget.open && review === v.generation)
                setReview(undefined);
            }}
          >
            <summary>
              <History size={16} />
              <b>Generation {v.generation}</b>
              {!i && <span className="environment">Active</span>}
              <span>
                {prior
                  ? changes.join(", ") || "No comparable changes"
                  : "First recorded state"}
              </span>
            </summary>
            <small>
              {v.release} · {attribution(v)}
            </small>
            {(!v.complete || !active.complete) && (
              <p>
                Restore requires complete access to both versions. Ask an
                administrator to review visibility.
              </p>
            )}
            {review === v.generation ? (
              <>
                <p>
                  Restore {agent} in {environment} from generation{" "}
                  {v.generation}? Publishing creates a new generation for this
                  agent only. Other agents and earlier versions stay unchanged.
                </p>
                <VersionDiff from={active} to={v} />
              </>
            ) : (
              compareFields({}, v.config).map(({ key, field, after }) => (
                <div
                  className="version-field"
                  key={JSON.stringify([key, field])}
                >
                  <b>{fieldLabel(key, field)}</b>
                  <pre>{display(after)}</pre>
                </div>
              ))
            )}
            {canRestore &&
              (review === undefined || review === v.generation) && (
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
