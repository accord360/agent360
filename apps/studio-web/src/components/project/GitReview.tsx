import {
  Button,
  NativeSelect,
  NativeSelectOption,
  Textarea,
} from "@accord360/ui";
import { useEffect, useRef, useState } from "react";
import {
  sourceRequest,
  type View,
  type ReviewOperation,
  type ReviewResult,
  type ReviewRecord,
} from "../../api/sources";
import { Changes } from "../source/SourceEditor";
import "./GitReview.css";

export function RevisionSummary({
  record,
  deployed,
}: {
  record: ReviewRecord;
  deployed: string | null;
}) {
  return (
    <dl className="review-revisions">
      <dt>Proposed</dt>
      <dd>{record.head ?? "Pending confirmation from Git"}</dd>
      <dt>Merged</dt>
      <dd>
        {record.remote?.merged ??
          (record.remote?.state === "closed"
            ? "Closed without merge"
            : "No merge recorded")}
      </dd>
      <dt>Deployed</dt>
      <dd>{deployed ?? "No verified deployment"}</dd>
    </dl>
  );
}

export function ReviewDiff({
  plan,
}: {
  plan: NonNullable<ReviewResult["plan"]>;
}) {
  return (
    <div className="source-editor review-diff">
      <h3>Changes for review</h3>
      <p>Owners · {plan.owners.join(", ")}</p>
      {plan.affected.some((k) => !plan.owners.includes(k)) && (
        <p>
          Also affected ·{" "}
          {plan.affected.filter((k) => !plan.owners.includes(k)).join(", ")}
        </p>
      )}
      {plan.impacts.map((note) => (
        <strong key={note}>{note}</strong>
      ))}
      {plan.files.map((f) => (
        <div key={f.path}>
          <code>{f.path}</code>
          <Changes original={f.before} next={f.after} />
        </div>
      ))}
    </div>
  );
}

const messages: Record<string, string> = {
  stale:
    "The branch or review changed. Copy your draft before refreshing the source.",
  unsupported:
    "This edit needs a supported writer or a matching trusted build check. Your draft is unchanged.",
  invalid: "Check the file format, field constraints and selected review.",
  denied: "This change requires access to every affected owner and file.",
  expired: "Your access expired. Copy your draft before reconnecting.",
  limit: "This edit exceeds the review size limit.",
};
export function GitReview({ view, ticket }: { view: View; ticket: string }) {
  const [files] = useState(() =>
    [...new Set(view.components.flatMap((c) => c.files))].sort(),
  );
  const [path, select] = useState("");
  const [draft, edit] = useState<string>();
  const [original, base] = useState("");
  const [preview, show] = useState<ReviewResult>();
  const [history, records] = useState<ReviewRecord[]>([]);
  const [previous, update] = useState("");
  const [busy, wait] = useState(false);
  const [error, alert] = useState("");
  const seq = useRef(0);
  async function run(
    operation: ReviewOperation,
    done: (value: ReviewResult) => void,
  ) {
    const id = ++seq.current;
    wait(true);
    alert("");
    const result = await sourceRequest({
      data: { action: "review", ticket, operation },
    }).catch(() => ({ error: "unavailable", review: undefined }));
    if (seq.current !== id) return;
    wait(false);
    if (result.error || !result.review) {
      alert(
        messages[result.error ?? ""] ??
          "Git did not confirm this request. Retry the same request to reconcile it.",
      );
      return;
    }
    done(result.review);
  }
  function reload() {
    void run({ kind: "history" }, (v) => records(v.history ?? []));
  }
  useEffect(() => {
    reload();
    return () => {
      seq.current++;
    };
  }, [ticket]);
  const dirty = draft !== undefined && draft !== original;
  const previousId = previous || undefined;
  const remote = view.remote_review;
  return (
    <section className="git-review" aria-label="Git reviews">
      <div className="source-heading">
        <h3>{remote ? "Propose a Git change" : "Compare a local change"}</h3>
        {remote && (
          <Button disabled={busy} variant="ghost" onClick={reload}>
            Review history
          </Button>
        )}
      </div>
      <p>
        Drafts stay in this tab. Refreshing or changing projects clears the
        draft. Reviewing a change leaves the running deployment untouched.
      </p>
      {history.map((r) => (
        <details key={r.id} open={history[0] === r}>
          <summary>
            {r.remote
              ? "Review #" + r.remote.id + " · " + r.remote.state
              : "Submission pending"}{" "}
            · {r.branch}
          </summary>
          <RevisionSummary record={r} deployed={view.deployed} />
          <Button
            variant="secondary"
            disabled={busy || !r.head}
            onClick={() => void run({ kind: "inspect", id: r.id }, reload)}
          >
            Check provider
          </Button>
        </details>
      ))}
      <fieldset disabled={busy}>
        <label>
          Source file
          <NativeSelect
            value={path}
            disabled={dirty}
            onChange={(e) => {
              const file = e.target.value;
              select(file);
              edit(undefined);
              show(undefined);
              update("");
              if (file)
                void run({ kind: "read", path: file }, (result) => {
                  const content = result.plan?.files[0]?.before;
                  if (content !== undefined) {
                    base(content);
                    edit(content);
                  }
                });
            }}
          >
            <NativeSelectOption value="">
              Choose a mapped file
            </NativeSelectOption>
            {files.map((f) => (
              <NativeSelectOption key={f} value={f}>
                {f}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
        {draft !== undefined && (
          <>
            <Textarea
              aria-label="Proposed source"
              spellCheck={false}
              value={draft}
              onChange={(e) => {
                edit(e.target.value);
                show(undefined);
              }}
            />
            {history.some((r) => r.remote?.state === "open") && (
              <label>
                Destination
                <NativeSelect
                  value={previous}
                  onChange={(e) => {
                    update(e.target.value);
                    show(undefined);
                  }}
                >
                  <NativeSelectOption value="">
                    New review against {view.binding.revision.name}
                  </NativeSelectOption>
                  {history
                    .filter(
                      (r, i) =>
                        r.remote?.state === "open" &&
                        r.base === view.binding.revision.commit &&
                        history.findIndex((v) => v.branch === r.branch) === i,
                    )
                    .map((r) => (
                      <NativeSelectOption value={r.id} key={r.id}>
                        Update #{r.remote?.id} with a replacement diff
                      </NativeSelectOption>
                    ))}
                </NativeSelect>
              </label>
            )}
            <div className="source-heading">
              <Button
                variant="ghost"
                disabled={!dirty}
                onClick={() => {
                  edit(original);
                  show(undefined);
                  alert("");
                }}
              >
                Discard draft
              </Button>
              <Button
                disabled={!dirty}
                variant="secondary"
                onClick={() =>
                  void run(
                    {
                      kind: "preview",
                      path,
                      after: draft,
                      previous: previousId,
                    },
                    show,
                  )
                }
              >
                Preview changes
              </Button>
            </div>
            {preview?.plan && <ReviewDiff plan={preview.plan} />}
            {remote && preview?.confirmation && (
              <>
                <p>
                  <code>{preview.branch}</code> →{" "}
                  <strong>{preview.target}</strong>
                </p>
                <Button
                  onClick={() =>
                    void run(
                      {
                        kind: "submit",
                        path,
                        after: draft,
                        previous: previousId,
                        confirmation: preview.confirmation!,
                      },
                      () => {
                        show(undefined);
                        edit(original);
                        update("");
                        reload();
                      },
                    )
                  }
                >
                  {previous
                    ? "Confirm and update review"
                    : "Confirm and open review"}
                </Button>
              </>
            )}
          </>
        )}
      </fieldset>
      {busy && <p role="status">Checking Git…</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
