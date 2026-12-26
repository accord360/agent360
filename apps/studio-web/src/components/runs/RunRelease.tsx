import { Fragment } from "react";
import type { Checkout } from "../../api/checkout";
import type { ReleasePin, Execution } from "../../api/runs";

function buildLabel(p: ReleasePin) {
  const state = p.evidence.state;
  return typeof state === "string"
    ? state
    : "dirty · " +
        Object.entries(state.dirty)
          .filter(([, v]) => v)
          .map(([k]) => k)
          .join(", ");
}
export function CheckoutStatus({
  repo,
  commit,
  state,
}: {
  repo: Checkout;
  commit?: string | null;
  state?: ReleasePin["evidence"]["state"];
}) {
  if (!commit)
    return (
      <>
        {repo.changes.length > 0 ? "Checkout has changes · " : ""}Deployed Git
        revision unavailable
      </>
    );
  return (
    <>
      {commit !== repo.commit || repo.changes.length
        ? "Pending source changes"
        : state && state !== "clean"
          ? "Same base commit · Build contents unverified"
          : "Checkout matches deployed revision"}{" "}
      · Deployed <code title={commit}>{commit.slice(0, 12)}</code>
    </>
  );
}
export function RunRelease({
  execution,
  repo,
}: {
  execution?: Execution;
  repo?: Checkout;
}) {
  if (execution?.status !== "recorded")
    return <small>Recorded release unknown · No build evidence retained</small>;
  const { recorded: p, active, graph, sources } = execution;
  const same = repo?.repository === p.repository && repo?.directory === p.root;
  const revision = (name: string, hash: string) => (
    <div key={name}>
      <dt>{name}</dt>
      <dd>
        <code>{hash}</code>
        {sources?.[name]?.map((path) => (
          <div key={path}>
            <code>{path}</code>
          </div>
        ))}
      </dd>
    </div>
  );
  return (
    <details className="run-identifiers run-release">
      <summary>
        Recorded release · {p.evidence.commit?.slice(0, 12) ?? "Commit unknown"}{" "}
        · {buildLabel(p)}
        {active && active.release_id !== p.release_id ? " · Historical" : ""}
      </summary>
      <p>
        {p.reviewed ? "Reviewed deployment" : "Local build"} ·{" "}
        {p.workspace.tenant} / {p.workspace.project} / {p.workspace.environment}{" "}
        · {p.application}
      </p>
      <dl>
        {revision("Repository", p.repository ?? "Unknown")}
        {revision("Project root", p.root ?? "Unknown")}
        {revision("Recorded commit", p.evidence.commit ?? "Unknown")}
        {revision("Release ID", p.release_id)}
        {execution.execution_id &&
          revision("Trace correlation", execution.execution_id)}
        {revision("Executable SHA-256", p.artifact)}
        {revision("Manifest", p.manifest)}
        {revision("Settings", p.settings)}
        {revision("Effective configuration", p.configuration)}
        {revision(
          "Active release",
          active
            ? active.release_id + " · Generation " + active.generation
            : "Unavailable",
        )}
        {repo &&
          revision("Current checkout", repo.repository + " · " + repo.commit)}
      </dl>
      {repo && same && (
        <p>
          <CheckoutStatus
            repo={repo}
            commit={active?.commit}
            state={active?.state}
          />
        </p>
      )}
      {active?.worker === "blocked" && (
        <p role="alert">
          Worker unavailable for new runs. Verify the artifact, configuration,
          storage and access.
        </p>
      )}
      {active?.worker === "retained" && (
        <p>Retained worker · Only original runs can resume here.</p>
      )}
      <strong>Original workflow and placements</strong>
      {graph ? (
        <dl>
          {revision(graph.workflow, graph.revision)}
          {Object.entries(graph.nodes).map(([node, item]) => (
            <Fragment key={node}>
              {revision(item.placement, item.revision)}
              {item.inline && (
                <small>Inline step defined by {graph.workflow}</small>
              )}
              {Object.entries(item.targets).map(([key, r]) => revision(key, r))}
            </Fragment>
          ))}
          {Object.entries(graph.resources).map(([key, r]) => revision(key, r))}
        </dl>
      ) : (
        <p>Original definition unavailable</p>
      )}
      <small>
        {sources && Object.keys(sources).length
          ? "Source paths are relative to the project root at the recorded commit."
          : "Historical source paths unavailable."}
      </small>
    </details>
  );
}
