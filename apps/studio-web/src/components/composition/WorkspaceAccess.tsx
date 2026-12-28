import { useRef } from "react";
import { Link } from "@tanstack/react-router";
import type { App, Rights } from "../../api";
import { title } from "../../triggeredWorkflows";
import "./WorkspaceAccess.css";

type Access = {
  step?: string;
  sandbox?: string;
  access: {
    files: string[];
    mounts: string[];
    commands: string[];
    skills: string[];
    search?: string;
    observe?: boolean;
    interact?: boolean;
    inspect?: boolean;
  };
};
type Policy = {
  mounts: {
    path: string;
    filesystem: { mode: string; kind: string; max_bytes: number };
  }[];
  tools: string[];
  ttl_ms: number;
  lifetime: string;
  max_requests: number;
  max_bytes: number;
};
type Runner = {
  provider: string;
  isolated: boolean;
  timeout_ms: number;
  max_output_bytes: number;
  view: {
    kind: string;
    root?: string;
    inputs?: Record<string, string>;
    outputs?: Record<string, string>;
  };
};
const display = (key: string) => title(key.split("/").at(-1) ?? key);
function files(ops: string[]) {
  return (
    ops
      .map((op) => (op === "propose_write" ? "Propose write" : title(op)))
      .join(", ") || "None"
  );
}
export function WorkspaceAccess({
  app,
  rights,
  selected,
  pending = false,
  hideEmpty = false,
}: {
  app: App;
  rights: Rights;
  selected: string;
  pending?: boolean;
  hideEmpty?: boolean;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  if (!rights.read || !rights.full_catalog)
    return <p>Workspace details require project read access.</p>;
  if (pending) return <p role="status">Loading workspace settings…</p>;
  const entries = app.sources?.entries;
  if (!entries || !Object.hasOwn(entries, selected))
    return <p>Workspace settings unavailable for this release.</p>;
  const owner = /^(workspace|sandbox)\//.test(selected);
  const keys = (
    selected.startsWith("workspace/")
      ? [selected]
      : entries[selected].dependencies
  ).filter((k) => k.startsWith("workspace/") && Object.hasOwn(entries, k));
  if (!keys.length)
    return hideEmpty ? null : <p className="workspace-empty">No workspace attached</p>;
  return (
    <section className="ws-access">
      <button
        type="button"
        ref={opener}
        aria-haspopup="dialog"
        onClick={() => dialog.current?.showModal()}
      >
        Workspace access <span aria-hidden="true">↗</span>
      </button>
      <dialog
        aria-label="Workspace access"
        ref={dialog}
        onClose={() => opener.current?.focus()}
      >
        <header>
          <strong>Workspace access</strong>
          <button type="button" onClick={() => dialog.current?.close()}>
            Close
          </button>
        </header>
        <div className="ws-body">
          <p>
            {app.workspace.environment} · Running generation {app.generation}.
            Drafts stay separate.
          </p>
          {keys.map((k) => {
            const fields = entries[k].schema?.properties;
            const policy: Policy | undefined = fields?.workspace?.const;
            if (!policy || !Array.isArray(policy.mounts))
              return <p key={k}>This release has no mount details.</p>;
            const uses: Record<string, Access[]> = { ...fields?.consumers?.const };
            if (selected.startsWith("step/")) {
              try {
                const [workflow, step] = JSON.parse(selected.slice(5));
                const parent = "workflow/" + workflow;
                if (Object.hasOwn(entries, parent) && Array.isArray(uses[parent]))
                  uses[selected] = uses[parent].filter(use => use.step === step);
              } catch { return <p key={k}>Step access unavailable.</p>; }
            }
            const consumers = Object.keys(uses).filter(
              (id) =>
                Object.hasOwn(entries, id) &&
                entries[id].dependencies.includes(k),
            );
            const show = owner
              ? consumers
              : consumers.filter((id) => id === selected);
            const runners = selected.startsWith("sandbox/")
              ? [selected]
              : show.flatMap((id) => uses[id].map((u) => u.sandbox));
            return (
              <article key={k}>
                <h3>{display(k)}</h3>
                <p>
                  {title(policy.lifetime)} lifetime · {policy.ttl_ms / 1000}s ·{" "}
                  {policy.max_requests} requests · {policy.max_bytes} bytes
                </p>
                <p>Declared tools · {files(policy.tools)}</p>
                <ul>
                  {policy.mounts.map((m) => (
                    <li key={m.path}>
                      <code>{m.path}</code> · {title(m.filesystem.kind)} ·{" "}
                      {m.filesystem.mode === "review"
                        ? "Review required for changes"
                        : "Read only"}{" "}
                      · {m.filesystem.max_bytes} bytes
                    </li>
                  ))}
                </ul>
                {show.flatMap((id) =>
                  uses[id].map((u, i) => (
                    <div key={id + i}>
                      <b>
                        {display(id)} {u.step && "· " + title(u.step)}
                      </b>
                      <p>Requested tools · {files(u.access.files)}</p>
                      <p>
                        Visible mounts ·{" "}
                        {policy.mounts
                          .filter(
                            (m) =>
                              !u.access.mounts.length ||
                              u.access.mounts.includes(m.path),
                          )
                          .map((m) => m.path)
                          .join(", ") || "None"}
                      </p>
                      {u.access.skills.length > 0 && (
                        <p>Skills · {u.access.skills.join(", ")}</p>
                      )}
                      {u.access.search && (
                        <p>Search · {title(u.access.search)}</p>
                      )}
                      {u.access.commands.length > 0 && (
                        <p>Commands · {u.access.commands.join(", ")}</p>
                      )}
                      {u.access.inspect && <p>Code inspection · Read only</p>}
                      {u.access.observe && (
                        <p>
                          Desktop ·{" "}
                          {u.access.interact
                            ? "Interaction requires confirmation"
                            : "Observe only"}
                        </p>
                      )}
                    </div>
                  )),
                )}
                {!show.length && <p>No active consumer in this view.</p>}
                {[...new Set(runners)].map((id) => {
                  if (!id) return null;
                  if (
                    !Object.hasOwn(entries, id) ||
                    !entries[id].dependencies.includes(k)
                  )
                    return (
                      <p key="missing">
                        Sandbox unavailable. Check project access and the
                        deployed provider.
                      </p>
                    );
                  const s: Runner | undefined =
                    entries[id].schema?.properties?.sandbox?.const;
                  if (!s)
                    return (
                      <p key={id}>
                        Command visibility unavailable for this release.
                      </p>
                    );
                  return (
                    <section key={id}>
                      <h4>Sandbox · {display(id)}</h4>
                      {s.provider === "local" ? (
                        <p className="ws-warning">
                          LocalSandbox runs with host permissions. Use a trusted
                          single-operator machine only.
                        </p>
                      ) : (
                        <p>
                          {title(s.provider)} ·{" "}
                          {s.isolated ? "Isolation required" : "Host access"}
                        </p>
                      )}
                      <p>
                        {s.timeout_ms} ms · {s.max_output_bytes} output bytes
                      </p>
                      {s.view.kind === "staged" ? (
                        <>
                          <p>
                            Staged inputs ·{" "}
                            {Object.values(s.view.inputs ?? {}).join(", ") ||
                              "None"}
                          </p>
                          <p>
                            Candidate outputs ·{" "}
                            {Object.values(s.view.outputs ?? {}).join(", ") ||
                              "None"}
                            . Review or an authorized artifact sink is required.
                          </p>
                        </>
                      ) : (
                        <p>
                          {s.view.kind === "shared"
                            ? "Verified read-only view · " + s.view.root
                            : "Tools only · no workspace transfer"}
                        </p>
                      )}
                      <Link to="/components" search={{ component: id }}>
                        Inspect Sandbox revision
                      </Link>
                    </section>
                  );
                })}
                <p>
                  Runtime grants are checked per operation. No live grant is
                  implied. If unavailable, verify the binding and permissions
                  for this deployment.
                </p>
                <p>
                  Used by ·{" "}
                  {consumers.map(display).join(", ") || "No active consumers"}
                </p>
                <Link to="/components" search={{ component: k }}>
                  Inspect workspace revision
                </Link>
                <p>
                  Reviewed settings ·{" "}
                  {fields?.revision?.const?.slice(0, 12) || "Unknown"} ·{" "}
                  {entries[k].read_only || "Review in Git"}
                </p>
              </article>
            );
          })}
        </div>
      </dialog>
    </section>
  );
}
