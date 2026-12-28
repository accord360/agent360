import { SettingsInputs, TriggerInputs } from "./TypedInputs";
import { useState, useEffect } from "react";
import {
  Button,
  NativeSelect,
  NativeSelectOption,
  Textarea,
} from "@accord360/ui";
import { GitBranch, FolderGit2 } from "lucide-react";
import { api, type App, type Rights, type Command } from "../../api";
import type {
  Checkout,
  LocalResult,
  Patch,
  TriggerPlan,
} from "../../api/checkout";
import { Instructions } from "../agents/Instructions";
import { Changes } from "./SourceEditor";
import { CheckoutStatus } from "../runs/RunRelease";
import "./LocalEditor.css";

export function Repository({
  rights,
  app,
  selected,
}: {
  rights: Rights;
  app: App;
  selected?: string;
}) {
  const repo = rights.checkout;
  if (!rights.linked) return null;
  if (!repo)
    return (
      <aside className="git-info">
        Git-linked project · Read only. Verify the checkout, project binding and
        local writer access. Database publication is disabled.
      </aside>
    );
  const paths = selected ? repo.paths[selected] : undefined;
  return (
    <aside className="git-info" aria-label="Repository and release">
      <div>
        <FolderGit2 size={17} />
        <strong>{repo.repository}</strong>
        <GitBranch size={15} />
        {repo.branch ?? "Detached HEAD"}
        <code title={repo.commit}>{repo.commit.slice(0, 10)}</code>
        <span>
          Target <b>{repo.target}</b>
        </span>
        <span className="git-mode">
          {repo.writable ? "Local checkout" : repo.settingsGranted ? "Agent settings only" : "Read only"}
        </span>
      </div>
      <div>
        <code>
          {paths?.join(", ") ??
            (repo.directory === "." ? "" : repo.directory + "/") +
              "src/agent360_src/"}
        </code>
      </div>
      <div>
        {app.workspace.environment} · Running {app.release} · Generation{" "}
        {app.generation} · Build{" "}
        <code title={app.build ?? undefined}>
          {app.build?.slice(0, 12) ?? "unknown"}
        </code>{" "}
        ·{" "}
        <CheckoutStatus
          state={app.serving?.evidence.state}
          repo={repo}
          commit={
            app.serving?.repository === repo.repository &&
            app.serving.root === repo.directory
              ? app.serving.evidence.commit
              : null
          }
        />
      </div>
      {repo.changes.length > 0 && (
        <details>
          <summary>
            Existing Git changes · {repo.changes.length} mapped entries
          </summary>
          {repo.changes.map((c) => (
            <div key={c.state + c.path}>
              <b>{c.state}</b> · {c.kind} <code>{c.path}</code>
            </div>
          ))}
        </details>
      )}
    </aside>
  );
}
export function SourcePicker({
  keys,
  context,
  effective,
  dirty,
  refresh,
}: {
  keys: string[];
  context: Checkout;
  effective?: string;
  dirty: (b: boolean) => void;
  refresh: () => Promise<void>;
}) {
  const choices = keys.filter((key) => context.paths[key]?.length);
  const [choice, choose] = useState("");
  const [modified, modify] = useState(false);
  const current = choices.includes(choice) ? choice : choices[0];
  if (!current) return <p>No approved mapping for this component.</p>;
  return (
    <>
      <NativeSelect
        aria-label="Source component"
        value={current}
        onChange={(e) => {
          if (!modified || confirm("Discard unsaved local changes?")) {
            modify(false);
            dirty(false);
            choose(e.target.value);
          }
        }}
      >
        {choices.map((key) => (
          <NativeSelectOption key={key} value={key}>
            {key}
          </NativeSelectOption>
        ))}
      </NativeSelect>
      <LocalEditor
        key={current}
        owner={current}
        context={context}
        effective={current.startsWith("prompt/") ? effective : undefined}
        dirty={(v) => {
          dirty(v);
          modify(v);
        }}
        refresh={refresh}
      />
    </>
  );
}

export function LocalEditor({
  owner,
  context,
  effective,
  dirty,
  refresh,
  visual = false,
  suggestion,
}: {
  owner: string;
  context: Checkout;
  effective?: string;
  dirty: (b: boolean) => void;
  refresh: () => Promise<void>;
  visual?: boolean;
  suggestion?: string;
}) {
  const [state, set] = useState<LocalResult>();
  const [invalid, setInvalid] = useState(false);
  const [operation, plan] = useState<TriggerPlan>();
  const registration = owner === "registration/triggers" && !!context.writers;
  const typed = context.writers?.[owner] === "settings";
  const pair = context.pairs?.[owner];
  const blocked = context.blocked?.[owner];
  const [edits, edit] = useState<Patch[]>([]);
  const [busy, working] = useState(false);
  const [error, fail] = useState("");
  const [message, notify] = useState("");
  const [modified, modify] = useState(false);
  const draft = state?.draft;
  const stale = !!draft && state?.base !== draft.base;
  const review = state?.ticket && state.diff?.length;
  const changedContext = !!state && state.context.identity !== context.identity;
  const writable = context.writable && !blocked && !changedContext && !busy;
  function accept(r: LocalResult) {
    setInvalid(false);
    set(r);
    plan(r.draft?.operation);
    edit(r.draft?.edits ?? []);
    modify(false);
    dirty(false);
  }
  async function perform(action: Command["action"]) {
    working(true);
    fail("");
    notify("");
    try {
      const r = await api<LocalResult>({
        action,
        key: owner,
        ticket: state?.ticket,
        config: {
          base: state?.base,
          revision: draft?.revision,
          edits: action === "git-save" && !registration ? edits : undefined,
          operation: action === "git-save" ? operation : undefined,
        },
      });
      if (action === "git-apply") {
        set(undefined);
        dirty(false);
        notify(
          "Applied locally. Review the unstaged Git diff. The running application is unchanged.",
        );
        await refresh();
        if (registration) {
          plan(undefined);
          edit([]);
          notify(
            "Applied locally. Rebuild to load the updated trigger registry.",
          );
        } else
          accept(await api<LocalResult>({ action: "git-open", key: owner }));
      } else {
        accept(r);
        if (action === "git-save") notify("Draft saved. No files changed.");
      }
    } catch (e) {
      fail(e instanceof Error ? e.message : "Unable to verify source.");
      set((old) =>
        old ? { ...old, ticket: undefined, diff: undefined } : old,
      );
    } finally {
      working(false);
    }
  }
  useEffect(() => {
    let active = true;
    api<LocalResult>({ action: "git-open", key: owner })
      .then((r) => {
        if (active) accept(r);
      })
      .catch((e) => {
        if (active) fail(e.message);
      });
    return () => {
      active = false;
    };
  }, [owner, context.identity]);
  function update(id: string, next: string | null) {
    const file = state?.files.find((f) => f.id === id);
    const updated = edits.filter((e) => e.id !== id);
    if (file && next !== file.text) updated.push({ id, next });
    edit(updated);
    modify(true);
    dirty(true);
    notify("");
  }
  return (
    <section className="source-editor git-local">
      <div className="git-actions">
        <strong>
          {review
            ? "Review local changes"
            : modified
              ? "Unsaved edits"
              : stale
                ? "Draft needs comparison"
                : draft
                  ? "Saved draft"
                  : "Checkout"}
        </strong>
        <Button
          size="sm"
          variant="secondary"
          disabled={busy}
          onClick={() => {
            if (
              !modified ||
              confirm("Reload the saved draft and discard unsaved changes?")
            )
              void perform("git-open");
          }}
        >
          Refresh source
        </Button>
      </div>
      {error && <p role="alert">{error}</p>}
      {message && <p role="status">{message}</p>}
      {changedContext && (
        <p role="alert">
          Repository context changed. Reload Studio before continuing.
        </p>
      )}
      {stale && (
        <p role="alert">
          Source or index changed since this draft. Compare your draft against
          the current files below before saving a new base.
        </p>
      )}
      {blocked && <p>{blocked}</p>}
      {state && !review && writable && typed && (
        <SettingsInputs
          key={state.base + draft?.revision}
          files={state.files}
          invalid={setInvalid}
          owner={owner}
          edits={edits}
          change={(updates) => {
            const changed = updates.filter((e) =>
              state.files.some((f) => e.id === f.id && f.text !== e.next),
            );
            edit(changed);
            modify(true);
            dirty(true);
            notify("");
          }}
        />
      )}
      {state && !review && writable && registration && (
        <TriggerInputs
          files={state.files}
          value={operation}
          change={(op) => {
            plan(op);
            edit([]);
            modify(true);
            dirty(true);
            notify("");
          }}
        />
      )}
      {state?.files.map((file) => {
        const patch = edits.find((p) => p.id === file.id);
        const value = patch ? patch.next : file.text;
        const diff = state.diff?.find((f) => f.id === file.id);
        if (
          (review && !diff) ||
          (registration && writable && !patch && !review)
        )
          return null;
        return (
          <div className="git-file" key={file.id}>
            <div>
              <b>
                {diff?.kind ?? (file.text === null ? "New file" : "Source")}
              </b>{" "}
              · <code>{file.path}</code>
            </div>
            <small>Owners · {file.owners.join(", ")}</small>
            {effective !== undefined && file.path.endsWith(".md") && (
              <details>
                <summary>
                  Running instructions ·{" "}
                  {effective.trimEnd() === file.text?.trimEnd()
                    ? "match checkout"
                    : "differ from checkout"}
                </summary>
                <pre>{effective}</pre>
              </details>
            )}
            {diff ? (
              <Changes original={diff.text ?? ""} next={diff.next ?? ""} />
            ) : (
              <>
                {stale && patch && (
                  <Changes original={file.text ?? ""} next={patch.next ?? ""} />
                )}
                {pair && file.text && writable && !stale && (
                  <label>
                    Destination workflow for {pair.trigger.replaceAll("_", " ")}
                    <NativeSelect
                      aria-label="Destination workflow"
                      value={
                        value
                          ?.split("\n")
                          [pair.line - 1]?.split("=> ")[1]
                          ?.split(")")[0] ?? pair.destination
                      }
                      onChange={(event) => {
                        const lines = file.text!.split("\n");
                        const i = pair.line - 1;
                        lines[i] = lines[i].replace(
                          "=> " + pair.destination + ");",
                          "=> " + event.target.value + ");",
                        );
                        update(file.id, lines.join("\n"));
                      }}
                    >
                      <NativeSelectOption value={pair.destination}>
                        {pair.workflow} (current)
                      </NativeSelectOption>
                      {Object.entries(pair.choices).map(([id, name]) => (
                        <NativeSelectOption key={id} value={name}>
                          {id}
                        </NativeSelectOption>
                      ))}
                    </NativeSelect>
                  </label>
                )}
                {typed ||
                registration ||
                context.writers?.[owner] === "route-pair" ? (
                  patch ? (
                    <Changes original={file.text ?? ""} next={value ?? ""} />
                  ) : (
                    <details>
                      <summary>Current source</summary>
                      <pre>{value}</pre>
                    </details>
                  )
                ) : value === null && patch ? (
                  <p>Removal proposed</p>
                ) : visual && file.path.endsWith(".md") ? (
                  <>
                    {suggestion &&
                      writable &&
                      !stale &&
                      suggestion !== value && (
                        <Button
                          onClick={() => {
                            if (
                              !patch ||
                              confirm(
                                "Replace the current editor text with your tested instructions?",
                              )
                            )
                              update(file.id, suggestion);
                          }}
                        >
                          Use tested instructions
                        </Button>
                      )}
                    <Instructions
                      value={value ?? ""}
                      change={(next) => update(file.id, next)}
                      editable={context.writable}
                      busy={!writable}
                    />
                  </>
                ) : (
                  <Textarea
                    aria-label={"Source · " + file.path}
                    rows={16}
                    value={value ?? ""}
                    readOnly={!writable}
                    onChange={(e) => update(file.id, e.target.value)}
                    spellCheck={false}
                  />
                )}
                {!context.writers &&
                  !visual &&
                  writable &&
                  file.text !== null && (
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() =>
                        update(file.id, value === null ? file.text : null)
                      }
                    >
                      {value === null ? "Undo removal" : "Propose removal"}
                    </Button>
                  )}
              </>
            )}
          </div>
        );
      })}
      {state && context.writable && !blocked && (
        <div className="git-actions">
          {review ? (
            <>
              <span>
                Only the reviewed files will change. No commit, rebuild or
                deployment.
              </span>
              <Button
                variant="secondary"
                disabled={busy}
                onClick={() =>
                  set({ ...state, ticket: undefined, diff: undefined })
                }
              >
                Back to draft
              </Button>
              <Button
                disabled={!writable}
                onClick={() => void perform("git-apply")}
              >
                Apply locally
              </Button>
            </>
          ) : (
            <>
              {draft && (
                <Button
                  variant="ghost"
                  disabled={!writable}
                  onClick={() => {
                    if (
                      confirm("Discard this saved draft and any unsaved edits?")
                    )
                      void perform("git-discard");
                  }}
                >
                  Discard draft
                </Button>
              )}
              <Button
                variant="secondary"
                disabled={
                  !writable ||
                  invalid ||
                  (registration ? !operation : !edits.length) ||
                  (!modified && !stale)
                }
                onClick={() => void perform("git-save")}
              >
                {stale ? "Save against current source" : "Save draft"}
              </Button>
              <Button
                disabled={!writable || invalid || !draft || modified || stale}
                onClick={() => void perform("git-review")}
              >
                Review changes
              </Button>
            </>
          )}
        </div>
      )}
    </section>
  );
}
