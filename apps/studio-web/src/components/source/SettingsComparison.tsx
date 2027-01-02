import { useEffect, useState } from "react";
import { api, type Config, type Detail } from "../../api";
import type { Trace } from "../../api/runs";
import "./SettingsComparison.css";
import { compareFields } from "../../comparison";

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
  const running = active?.config ?? detail.component.config;
  const source = detail.default;
  const proposed = candidate?.unavailable
    ? undefined
    : candidate?.removed
      ? {}
      : candidate?.config;
  const stages = { source, checkout, draft, proposed };
  const fields = Array.from(
    new Set(
      [running, ...Object.values(stages)].flatMap((stage) =>
        Object.keys(stage ?? {}),
      ),
    ),
  );
  const differences = new Map(
    Object.entries(stages).map(([name, stage]) => {
      const complete = name === "source" || name === "proposed";
      const rows = stage
        ? compareFields({ current: running }, { current: stage }, complete)
        : [];
      return [name, new Map(rows.map((row) => [row.field, row.change]))];
    }),
  );
  const runningLabel = active ? "Running · Active" : "Running locally";
  const stageLabels = {
    source: "Build source",
    proposed: candidate?.commit
      ? "Candidate · " + candidate.commit.slice(0, 10)
      : "Candidate",
    draft: "Draft",
    checkout: "Checkout",
  };
  function cell(name: keyof typeof stages, field: string, fallback: string) {
    const stage = stages[name];
    const change = differences.get(name)?.get(field);
    return (
      <td data-stage={stageLabels[name]}>
        {stage ? show(stage[field]) : fallback}
        {change && (
          <strong className="stage-change">{change} vs running</strong>
        )}
      </td>
    );
  }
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
      <p>
        Build source shows the settings supplied with the build. Compare the
        proposed candidate with what runs in this environment.
      </p>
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
      {candidate?.removed && !candidate.unavailable && (
        <p>The candidate removes this component.</p>
      )}
      <div
        className="settings-table"
        role="region"
        aria-label="Stage values"
        tabIndex={0}
      >
        <table>
          <thead>
            <tr>
              <th scope="col">Setting</th>
              {draft !== undefined && column("Draft")}
              {checkout !== undefined && column("Checkout")}
              {column("Build source")}
              {column("Candidate", candidate?.commit)}
              {column(runningLabel, active?.commit)}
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
                {draft !== undefined && cell("draft", field, "No draft")}
                {checkout !== undefined &&
                  cell("checkout", field, "SDK default")}
                {cell("source", field, "Unavailable")}
                {cell(
                  "proposed",
                  field,
                  candidate === null ? "None selected" : "Unavailable",
                )}
                <td
                  data-stage={
                    active?.commit
                      ? "Running · " + active.commit.slice(0, 10)
                      : runningLabel
                  }
                >
                  {show(running[field])}
                  {field === "max_model_calls" && running[field] != null && (
                    <small>
                      Configured maximum
                      {effective != null && (
                        <>
                          {" "}
                          · Effective limit {effective} · environment ceiling.
                          Saving this value again won’t raise the ceiling.
                        </>
                      )}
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
