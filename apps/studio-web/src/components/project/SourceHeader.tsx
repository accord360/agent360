import { useEffect, useState } from "react";
import { Link } from "@tanstack/react-router";
import { GitBranch, Copy, ChevronDown } from "lucide-react";
import type { App, Rights } from "../../api";
import { sourceRequest, type View } from "../../api/sources";
import "./SourceHeader.css";

type Props = {
  app: App;
  checkout: Rights["checkout"];
  checkoutExpires?: number;
};
export function sourceSummary({ app, checkout }: Props, view?: View) {
  if (checkout) {
    return {
      repository: checkout.repository,
      root: checkout.directory,
      branch: checkout.branch || "Detached HEAD",
      commit: checkout.commit,
      deployed:
        app.serving?.reviewed &&
        app.serving.repository === checkout.repository &&
        app.serving.root === checkout.directory
          ? app.serving.evidence.commit
          : null,
    };
  }
  if (!view || view.runtime_mismatch) return;
  const { identity, locator, revision } = view.binding;
  const { project } = identity;
  if (
    identity.tenant !== app.workspace.tenant ||
    project.id !== app.workspace.project ||
    project.application !== app.application
  )
    return;
  if (
    app.serving?.repository &&
    app.serving.repository !== locator &&
    app.serving.repository !== identity.repository
  )
    return;
  if (app.serving?.root && app.serving.root !== project.root) return;
  return {
    repository: locator,
    root: project.root,
    branch: revision.detached ? "Detached HEAD" : revision.name,
    commit: revision.commit,
    deployed: view.deployed,
  };
}
type Summary = NonNullable<ReturnType<typeof sourceSummary>>;
export function SourceDetails({ source }: { source: Summary }) {
  const [copy, setCopy] = useState("");
  const { repository, branch, root, commit, deployed } = source;
  return (
    <div className="source-header">
      <button
        type="button"
        popoverTarget="studio-source-details"
        aria-label={
          "Source details for " +
          repository +
          " on " +
          branch +
          ", " +
          commit.slice(0, 12)
        }
      >
        <span>{repository}</span>
        <GitBranch size={14} aria-hidden="true" />
        <span>{branch}</span>
        <code>{commit.slice(0, 12)}</code>
        <ChevronDown size={13} aria-hidden="true" />
      </button>
      <div popover="auto" id="studio-source-details">
        <strong>Project source</strong>
        <dl>
          <dt>Repository</dt>
          <dd>{repository}</dd>
          <dt>Branch</dt>
          <dd>{branch}</dd>
          <dt>Directory</dt>
          <dd>
            <code>{root || "."}</code>
          </dd>
          <dt>Source commit</dt>
          <dd>
            <code>{commit}</code>{" "}
            <button
              type="button"
              aria-label="Copy full commit hash"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(commit);
                  setCopy("Copied");
                } catch {
                  setCopy("Select the hash to copy it.");
                }
              }}
            >
              <Copy size={14} />
            </button>{" "}
            <span aria-live="polite">{copy}</span>
          </dd>
          {deployed && (
            <>
              <dt>Deployed commit</dt>
              <dd>
                <code>{deployed}</code>
                {deployed !== commit && " (differs from source)"}
              </dd>
            </>
          )}
        </dl>
        <Link to="/connect-project">Project source settings</Link>
      </div>
    </div>
  );
}

export function SourceHeader({ app, checkout, checkoutExpires }: Props) {
  const [source, setSource] = useState<Summary>();
  useEffect(() => {
    if (checkout) {
      if (!checkoutExpires || checkoutExpires <= Date.now()) {
        setSource(undefined);
        return;
      }
      setSource(sourceSummary({ app, checkout }));
      const timeout = setTimeout(
        () => setSource(undefined),
        checkoutExpires - Date.now(),
      );
      return () => clearTimeout(timeout);
    }
    let generation = 0;
    let timer: ReturnType<typeof setTimeout>;
    async function load() {
      const current = ++generation;
      clearTimeout(timer);
      setSource(undefined);
      const data = await sourceRequest({ data: { action: "status" } }).catch(
        () => undefined,
      );
      if (
        current !== generation ||
        !data?.view ||
        !data.expires ||
        data.expires <= Date.now()
      )
        return;
      setSource(sourceSummary({ app, checkout }, data.view));
      timer = setTimeout(() => setSource(undefined), data.expires - Date.now());
    }
    void load();
    window.addEventListener("focus", load);
    return () => {
      generation++;
      clearTimeout(timer);
      window.removeEventListener("focus", load);
    };
  }, [app, checkout, checkoutExpires]);
  return source ? (
    <SourceDetails key={source.commit} source={source} />
  ) : (
    <Link className="source-connect-link" to="/connect-project">
      <GitBranch size={15} />
      Connect project
    </Link>
  );
}
