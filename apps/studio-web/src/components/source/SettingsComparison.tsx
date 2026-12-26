import { useEffect, useState } from "react";
import { api, type Config, type Detail } from "../../api";
import type { Trace } from "../../api/runs";
import "./SettingsComparison.css";

const show = (v: unknown) =>
  v === undefined ? "—" : typeof v === "string" ? v : JSON.stringify(v);

export function SettingsComparison({
  detail,
  checkout,
  draft,
}: {
  detail: Detail;
  checkout?: Config | null;
  draft?: Config | null;
}) {
  const view = detail.reviewed;
  if (!view) return null;
  const { active, candidate } = view;
  const effective = active?.effective_limit ?? view.effective_limit;
  const fields = Array.from(
    new Set([
      ...Object.keys(detail.component.config),
      ...Object.keys(candidate?.config ?? {}),
      ...Object.keys(checkout ?? {}),
      ...Object.keys(draft ?? {}),
    ]),
  );
  if (!fields.length) return null;
  const column = (label: string, commit?: string) => (
    <th scope="col">
      {label}
      {commit && <code title={commit}>{commit.slice(0, 10)}</code>}
    </th>
  );
  return (
    <section className="settings-stages" aria-label="Git settings comparison">
      <h3>Settings by stage</h3>
      {view.drift && (
        <p role="alert">
          {view.status === "verified"
            ? "Catalog drift detected. The verified release is serving. Check the frozen catalog and rebuild the derived index from the retained artifact."
            : "Database settings differ from this build. The harness is using the compiled settings."}
        </p>
      )}
      {view.status === "read-only" && (
        <p>Read-only discovery. This store cannot retain verified releases.</p>
      )}
      <div className="settings-table">
        <table>
          <thead>
            <tr>
              <th scope="col">Setting</th>
              {draft !== undefined && column("Draft")}
              {column(checkout === undefined ? "Build source" : "Checkout")}
              {column("Candidate", candidate?.commit)}
              {column(active ? "Active" : "Running locally", active?.commit)}
            </tr>
          </thead>
          <tbody>
            {fields.map((field) => (
              <tr key={field}>
                <th scope="row">
                  {field.replaceAll("_", " ")}
                  {active?.fields?.[field] && (
                    <small>
                      {active.fields[field].owner} ·{" "}
                      {active.fields[field].origin}
                    </small>
                  )}
                </th>
                {draft !== undefined && (
                  <td>{draft === null ? "No draft" : show(draft[field])}</td>
                )}
                <td>
                  {checkout === null
                    ? "SDK default"
                    : show((checkout ?? detail.default)?.[field])}
                </td>
                <td>
                  {!candidate
                    ? "None selected"
                    : candidate.unavailable
                      ? "Unavailable"
                      : candidate.removed
                        ? "Removed"
                        : show(candidate.config?.[field])}
                </td>
                <td>
                  {show((active?.config ?? detail.component.config)[field])}
                  {field === "max_model_calls" && effective != null && (
                    <small>
                      Effective limit {effective} · environment ceiling
                    </small>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p>
        Saving a draft or importing a candidate leaves the running settings
        unchanged. Open a run to check its pinned settings.
      </p>
    </section>
  );
}

export function CheckoutComparison({
  owner,
  source,
  draft,
}: {
  owner: string;
  source: Config | null;
  draft: Config | null;
}) {
  const [record, set] = useState<Detail | null>();
  useEffect(() => {
    let current = true;
    api<Detail>({ action: "detail", key: owner })
      .then((value) => {
        if (current) set(value);
      })
      .catch(() => {
        if (current) set(null);
      });
    return () => {
      current = false;
    };
  }, [owner]);
  if (record === null) return <p>Release comparison unavailable.</p>;
  if (!record || record.component.kind + "/" + record.component.id !== owner)
    return null;
  return <SettingsComparison detail={record} checkout={source} draft={draft} />;
}

export function PinnedSettings({
  settings,
}: {
  settings: Trace["pinned_settings"];
}) {
  if (!settings) return null;
  if ("unavailable" in settings)
    return <p>Verified settings unavailable for this generation.</p>;
  return (
    <details className="run-identifiers">
      <summary>Run-pinned settings · {settings.commit.slice(0, 10)}</summary>
      <small>
        Commit {settings.commit}
        <br />
        Settings digest {settings.settings}
      </small>
      <ul>
        {Object.entries(settings.limits).map(([agent, limit]) => (
          <li key={agent}>
            {agent} · {limit} model calls maximum
          </li>
        ))}
      </ul>
      <small>
        Reviewed limits at admission. Current safety limits may be lower.
      </small>
    </details>
  );
}
