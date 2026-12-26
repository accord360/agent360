import { useState } from "react";
import { TextField } from "@accord360/ui";
import { GitBranch } from "lucide-react";
import type { View } from "../../api/sources";
import { GitReview } from "./GitReview";
export function SourceInventory({
  view,
  ticket,
}: {
  view: View;
  ticket?: string;
}) {
  const { identity, locator, revision, entry_path, entry_object } =
    view.binding;
  const [filter, set] = useState("");
  const matches = (text: string) =>
    text.toLowerCase().includes(filter.trim().toLowerCase());
  const files = view.files.filter(matches),
    components = view.components.filter(
      (c) => matches(c.key) || c.files.some(matches),
    );
  return (
    <div className="source-inventory">
      <div className="source-heading">
        <h2>{identity.project.id}</h2>
        <strong className="environment">
          {view.verified ? "Verified build inventory" : "Unverified source"}
        </strong>
      </div>
      <p>
        <GitBranch size={15} /> {locator} ·{" "}
        {revision.detached ? "Detached HEAD" : revision.name} ·{" "}
        <code title={revision.commit}>{revision.commit.slice(0, 12)}</code>
      </p>
      <details>
        <summary>Source identity</summary>
        <dl>
          <dt>Installation</dt>
          <dd>
            {identity.instance} / {identity.installation}
          </dd>
          <dt>Repository ID</dt>
          <dd>{identity.repository}</dd>
          <dt>Commit</dt>
          <dd>{revision.commit}</dd>
          <dt>Application</dt>
          <dd>{identity.project.application}</dd>
          <dt>Project root</dt>
          <dd>{identity.project.root}</dd>
          <dt>Entry point</dt>
          <dd>
            {entry_object
              ? entry_path
              : "Legacy project · entry point unavailable"}
          </dd>
          <dt>Object</dt>
          <dd>{entry_object ?? "Unavailable"}</dd>
        </dl>
      </details>
      <p role={view.runtime_mismatch ? "alert" : undefined}>
        {view.runtime_mismatch
          ? "Runtime identity mismatch. Combined actions are blocked."
          : view.deployed
            ? "Deployed commit · " +
              view.deployed +
              (view.deployed !== revision.commit
                ? " (differs from source)"
                : "")
            : "No verified deployment attached."}
      </p>
      <p>
        {view.verified
          ? "This inventory matches the trusted build record."
          : "File names and index claims come from Git. No matching build evidence is available."}
      </p>
      <div className="source-access">
        <strong>
          {ticket && view.remote_review ? "Review access" : "Read only"}
        </strong>
        <span>
          Local apply ·{" "}
          {view.local_apply ? "separate writer required" : "unavailable"}
        </span>
        <span>
          Remote review ·{" "}
          {ticket && view.remote_review ? "enabled" : "unavailable"}
        </span>
      </div>
      {ticket && <GitReview view={view} ticket={ticket} />}
      <TextField
        aria-label="Filter declarations and files"
        placeholder="Filter declarations and files"
        value={filter}
        onChange={(e) => set(e.target.value)}
      />
      <h3>
        {view.verified ? "Components" : "Index claims"} · {components.length}
      </h3>
      {components.length ? (
        <ul>
          {components.map((item) => (
            <li key={item.key}>
              <strong>{item.key}</strong> <small>{item.class}</small>
              {item.files.map((p) => (
                <code key={p}>{p}</code>
              ))}
            </li>
          ))}
        </ul>
      ) : (
        <p>No matching declarations. Browse the pinned files below.</p>
      )}
      <details open={!components.length}>
        <summary>Source files · {files.length}</summary>
        {files.map((p) => (
          <code key={p}>{p}</code>
        ))}
      </details>
    </div>
  );
}
