import { useState } from "react";
import {
  Bot,
  Clock3,
  CirclePlay,
  Flag,
  Code2,
  GitBranch,
  MessageSquare,
  Plus,
  Webhook,
  Workflow,
  Check,
  Copy,
} from "lucide-react";
import {
  Button,
  Checkbox,
  Dialog,
  DialogContent,
  DialogTitle,
  Textarea,
  TextField,
  useThemeAttributes,
} from "@accord360/ui";
import { api, type App, type Item, type Rights } from "../../api";
import type { LocalResult } from "../../api/checkout";
import {
  creationInventory,
  entry,
  generate,
  root,
  slug,
  type AgentInput,
  type Creation,
  type Inventory,
} from "../../api/creation";
import {
  sourceRequest,
  type ReviewOperation,
  type ReviewResult,
} from "../../api/sources";
import { sourceSummary } from "../project/SourceHeader";
import { RegistryChoice } from "../shared/RegistryChoice";
import { SurfaceChoices } from "../agents/SurfaceChoices";
import { title as surfaceTitle } from "../../triggeredWorkflows";

import { StepSummary, WorkflowSteps } from "./WorkflowSteps";
import "./CreateRust.css";

type Route = Extract<Creation, { kind: "route" }>;
type Review = {
  files: { path: string; before: string; after: string }[];
  target: string;
  local?: { config: { creation: Creation; base: string }; ticket: string };
  remote?: { ticket: string; operation: ReviewOperation };
  manual?: boolean;
};
const triggers = [
  ["schedule", "Schedule", Clock3],
  ["webhook", "Webhook", Webhook],
  ["message", "User message", MessageSquare],
] as const;
function available(inventory: Inventory, kind: string) {
  return Object.keys(inventory)
    .filter((k) => k.startsWith(kind + "/"))
    .map((k) => k.slice(kind.length + 1))
    .sort();
}
async function provider(
  ticket: string,
  operation: ReviewOperation,
): Promise<ReviewResult> {
  const result = await sourceRequest({
    data: { action: "review", ticket, operation },
  });
  if (!result.review)
    throw Error(
      result.error === "stale"
        ? "The source changed. Refresh and review the new revision."
        : result.error === "denied"
          ? "This connection lacks project creation access. Request a source author grant or use manual review."
          : "Git did not confirm the request. Retry the same request to check its status.",
    );
  return result.review;
}

export async function prepare(
  input: Creation,
  inventory: Inventory,
  app: App,
  rights: Rights,
  manual = false,
): Promise<Review> {
  const additions = generate(input, inventory);
  const checkout = rights.checkout;
  if (!manual && checkout?.createRust) {
    const config = { base: checkout.identity, creation: input };
    const result = await api<LocalResult>({
      action: "git-review",
      key: "studio/create",
      config,
    });
    if (
      !result.diff?.length ||
      !result.ticket ||
      result.context.identity !== checkout.identity
    )
      throw Error("Refresh the checkout and review again.");
    return {
      target: [
        checkout.repository,
        checkout.directory,
        checkout.branch,
        checkout.commit.slice(0, 12),
      ].join(" · "),
      files: result.diff.map((f) => ({
        path: f.path,
        before: f.text ?? "",
        after: f.next!,
      })),
      local: { ticket: result.ticket, config },
    };
  }
  if (!manual && !checkout) {
    const { view, reviewTicket } = await sourceRequest({
      data: { action: "status" },
    });
    if (
      view &&
      reviewTicket &&
      view.remote_review &&
      view.verified &&
      sourceSummary({ app, checkout }, view)
    ) {
      const operation = { kind: "create" as const, ...additions };
      const result = await provider(reviewTicket, operation);
      if (!result.confirmation || !result.plan)
        throw Error("No remote confirmation available.");
      return {
        files: result.plan.files,
        target: [
          view.binding.locator,
          view.binding.identity.project.root,
          view.binding.revision.commit.slice(0, 12),
          result.branch + " → " + result.target,
        ].join(" · "),
        remote: {
          ticket: reviewTicket,
          operation: { ...operation, confirmation: result.confirmation },
        },
      };
    }
  }
  return {
    manual: true,
    target: "Manual review · no writable project connected",
    files: [
      ...Object.entries(additions.modules).map(([path, after]) => ({
        path,
        before: "",
        after,
      })),
      {
        path: entry,
        before: "",
        after: [
          ...additions.imports,
          "",
          "// Inside agent360_sdk::project! (skip steps already selected)",
          ...additions.declarations,
        ].join("\n"),
      },
    ],
  };
}

function AgentFields({
  agent,
  change,
  inventory,
}: {
  agent: AgentInput;
  change: (a: AgentInput) => void;
  inventory: Inventory;
}) {
  const tools = available(inventory, "tool").filter(
    (id) =>
      inventory["tool/" + id] ===
      root + "tools/" + id.replaceAll("-", "_") + ".rs",
  );
  const models = available(inventory, "model-choice");
  return (
    <>
      <div className="rust-pair">
        <label>
          Agent name
          <TextField
            required
            maxLength={80}
            placeholder="Sales assistant"
            value={agent.name}
            onChange={(e) =>
              change({
                ...agent,
                name: e.target.value,
                id:
                  agent.id === slug(agent.name)
                    ? slug(e.target.value)
                    : agent.id,
              })
            }
          />
        </label>
        <label>
          Agent ID
          <TextField
            required
            maxLength={63}
            placeholder="sales-assistant"
            value={agent.id}
            onChange={(e) => change({ ...agent, id: e.target.value })}
          />
        </label>
      </div>
      <RegistryChoice
        required
        label="Model profile"
        options={models.map((key) => ({ key, name: key }))}
        placeholder="Select a profile"
        value={agent.model}
        change={(model) => change({ ...agent, model })}
      />
      {!models.length && (
        <p>Register a model profile in this project before adding an agent.</p>
      )}
      <label>
        Instructions
        <Textarea
          required
          rows={5}
          maxLength={16000}
          value={agent.instructions}
          placeholder="Describe the task, when to use tools and what to return…"
          onChange={(e) => change({ ...agent, instructions: e.target.value })}
        />
      </label>
      {tools.length > 0 && (
        <fieldset className="rust-tools">
          <legend>
            Tools <small>Optional</small>
          </legend>
          {tools.map((tool) => (
            <label key={tool}>
              <Checkbox
                checked={agent.tools.includes(tool)}
                onCheckedChange={(checked) =>
                  change({
                    ...agent,
                    tools: checked
                      ? [...agent.tools, tool]
                      : agent.tools.filter((t) => t !== tool),
                  })
                }
              />
              {tool}
            </label>
          ))}
        </fieldset>
      )}
    </>
  );
}

// Selections and imports can be hundreds of lines apart. Only collapse
// unchanged source after proving that every original line is still present.
function RegistrationDiff({
  before,
  after,
}: {
  before: string;
  after: string;
}) {
  const original = before.split("\n");
  const inserted: string[] = [];
  let cursor = 0,
    previous = -1;
  for (const line of after.split("\n")) {
    if (original[cursor] === line) {
      cursor++;
      continue;
    }
    if (cursor !== previous)
      inserted.push(
        "After line " + cursor + "  " + (original[cursor - 1] ?? "").trim(),
      );
    inserted.push("+ " + line);
    previous = cursor;
  }
  return cursor === original.length ? (
    <pre className="rust-insertions">{inserted.join("\n")}</pre>
  ) : (
    <>
      <pre>{before}</pre>
      <pre>{after}</pre>
    </>
  );
}

function FileReview({ review }: { review: Review }) {
  const [copy, setCopy] = useState("");
  return (
    <>
      <strong className="rust-target">
        <GitBranch size={15} />
        {review.target}
      </strong>
      {review.manual && (
        <p>
          Copy the new modules and insert the imports and declarations in your
          SDK project. For direct writes, connect a verified author checkout or
          review provider.
        </p>
      )}
      {review.files.map((f) => (
        <details key={f.path} open className="rust-file">
          <summary>
            <b>
              {f.before
                ? "Edit"
                : review.manual && f.path === entry
                  ? "Insert"
                  : "Add"}
            </b>{" "}
            <code>{f.path}</code>
          </summary>
          {f.before ? (
            <RegistrationDiff before={f.before} after={f.after} />
          ) : (
            <>
              <pre>{f.after}</pre>
              <Button
                variant="ghost"
                type="button"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(f.after);
                    setCopy(f.path);
                  } catch {
                    setCopy("failed");
                  }
                }}
              >
                <Copy size={14} />
                {copy === f.path ? "Copied" : "Copy code"}
              </Button>
            </>
          )}
        </details>
      ))}
      {copy === "failed" && (
        <p role="alert">Select the code above to copy it.</p>
      )}
    </>
  );
}

type Props = { app: App; rights: Rights; kind: "agent" | "route"; components?: Item[] };
export function CreateRust({ app, rights, kind, components = [] }: Props) {
  const theme = useThemeAttributes();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [review, show] = useState<Review>();
  const [receipt, finish] = useState("");
  const inventory = creationInventory(app.sources?.entries ?? {});
  const models = available(inventory, "model-choice");
  const channels = available(inventory, "surface");
  const agents = available(inventory, "agent"),
    workflows = available(inventory, "workflow").filter((id) =>
      inventory["workflow/" + id].startsWith(root + "workflows/"),
    );
  const initial: Route = {
    kind: "route",
    trigger: "schedule",
    id: "",
    time: "09:00",
    channel: [],
    workflow: "",
    destination: "steps",
    steps: [],
    agentId: "",
    agent: {
      name: "",
      id: "",
      model: models.length === 1 ? models[0] : "",
      instructions: "",
      tools: [],
    },
  };
  const [form, setForm] = useState(initial);
  const surfaces = typeof form.channel === "string" ? [form.channel] : form.channel;
  const change = (patch: Partial<Route>) => {
    setForm({ ...form, ...patch });
    setError("");
  };
  const creatingAgent = kind === "agent";
  const message = creatingAgent ? surfaces.length > 0 : form.trigger === "message";
  const steps = form.steps ?? [];
  const sequence = !creatingAgent && form.destination === "steps";
  const fields = (
    <AgentFields
      agent={form.agent}
      inventory={inventory}
      change={(agent) => change({ agent })}
    />
  );
  const options = (ids: string[]) => ids.map((key) => ({ key, name: key }));
  const channelPicker = (
    <div>
      <SurfaceChoices
        options={channels}
        selected={surfaces}
        required={!creatingAgent}
        change={(channel) => change({ channel })}
      />
      <small>
        {message && surfaces.length
          ? "Each selected surface uses the same workflow. Replies stay in the original conversation."
          : creatingAgent
            ? "Leave all surfaces off for an internal agent, or select one to generate a message workflow and reply."
            : "Choose at least one surface to receive messages."}
      </small>
    </div>
  );
  function setTrigger(trigger: Route["trigger"]) {
    if (trigger !== "message") return change({ trigger });
    const next = steps.filter((step) => step.kind !== "field");
    if (!next.some((step) => step.kind === "new-agent"))
      next.push({ kind: "new-agent" });
    change({
      trigger,
      destination: "steps",
      steps: next,
      workflow: form.destination === "existing" ? "" : form.workflow,
    });
  }
  const title = creatingAgent ? "New agent" : "New triggered workflow";
  const flow = creatingAgent ? form.agent.id + "-chat" : form.workflow;
  const input: Creation = creatingAgent
    ? message
      ? { ...form, trigger: "message", workflow: flow, destination: "inline" }
      : { kind: "agent", agent: form.agent }
    : form;
  const start = components.find(i => i.builtin?.id === "sdk.start")?.builtin;
  const end = components.find(i => i.builtin?.id === "sdk.end")?.builtin;
  const preview = async (manual = false) => {
    setBusy(true);
    setError("");
    try {
      show(await prepare(input, inventory, app, rights, manual));
    } catch (e) {
      setError(
        e instanceof Error
          ? e.message
          : "Unable to prepare the source changes.",
      );
    } finally {
      setBusy(false);
    }
  };
  async function apply() {
    if (!review) return;
    setBusy(true);
    setError("");
    try {
      if (review.local) {
        const result = await api<{ saved: boolean }>({
          action: "git-apply",
          key: "studio/create",
          ...review.local,
        });
        if (!result.saved)
          throw Error("Check the working tree before trying again.");
        finish("Applied locally · changes are unstaged");
      } else if (review.remote) {
        const result = await provider(
          review.remote.ticket,
          review.remote.operation,
        );
        if (!result.remote)
          throw Error(
            "Review is pending. Retry to reconcile the same request.",
          );
        finish(
          "Opened review #" +
            result.remote.id +
            " · " +
            result.remote.head.slice(0, 12),
        );
      }
    } catch (e) {
      setError(
        e instanceof Error
          ? e.message
          : "Review failed. Check your project and permissions.",
      );
    } finally {
      setBusy(false);
    }
  }
  function close() {
    if (busy) return;
    setOpen(false);
    show(undefined);
    setError("");
    if (receipt) {
      finish("");
      setForm(initial);
    }
  }
  return (
    <>
      <Button onClick={() => setOpen(true)}>
        <Plus size={16} />
        {title}
      </Button>
      <Dialog open={open} onOpenChange={(v) => (v ? setOpen(true) : close())}>
        <DialogContent
          {...theme}
          className={theme.className + " create-dialog rust-create"}
          aria-describedby={undefined}
          onInteractOutside={(e) => e.preventDefault()}
        >
          <DialogTitle>
            {receipt
              ? "Source ready for review"
              : review
                ? "Review Rust changes"
                : title}
          </DialogTitle>
          {receipt ? (
            <div className="rust-receipt" role="status">
              <Check />
              {receipt}
            </div>
          ) : null}
          {review ? (
            <div className="rust-scroll" key="review">
              <p>
                From the project directory in a trusted checkout, review the
                Rust changes, regenerate <code>studio.bindings.json</code> and
                verify the build before merging. Refresh Studio after
                rebuilding. Nothing runs or deploys automatically.
              </p>
              <pre>
                cargo run --locked -- generate-sources{"\n"}cargo run --locked
                -- check-sources
              </pre>
              <FileReview review={review} />
            </div>
          ) : (
            <form
              id="rust-create-form"
              className="rust-scroll rust-layout"
              onSubmit={(e) => {
                e.preventDefault();
                void preview();
              }}
            >
              <fieldset disabled={busy} className="rust-fields">
                {!creatingAgent && (
                  <>
                    <fieldset>
                      <legend>What starts this workflow?</legend>
                      <div className="rust-triggers">
                        {triggers.map(([value, label, Icon]) => (
                          <Button
                            type="button"
                            key={value}
                            variant="secondary"
                            aria-pressed={form.trigger === value}
                            onClick={() => setTrigger(value)}
                          >
                            <Icon size={16} />
                            {label}
                          </Button>
                        ))}
                      </div>
                    </fieldset>
                    {!message && (
                      <div className="rust-pair">
                        <label>
                          Trigger ID
                          <TextField
                            required
                            maxLength={63}
                            placeholder={
                              form.trigger === "schedule"
                                ? "daily-report"
                                : "new-lead"
                            }
                            value={form.id}
                            onChange={(e) => {
                              const id = e.target.value;
                              change({
                                id,
                                ...(sequence &&
                                (!form.workflow ||
                                  form.workflow === form.id + "-flow")
                                  ? { workflow: id ? id + "-flow" : "" }
                                  : {}),
                              });
                            }}
                          />
                        </label>
                        {form.trigger === "schedule" ? (
                          <label>
                            Daily at (UTC)
                            <TextField
                              type="time"
                              required
                              value={form.time}
                              onChange={(e) => change({ time: e.target.value })}
                            />
                          </label>
                        ) : (
                          <div>
                            <small>Verified caller required</small>
                            <code>/v1/webhooks/{form.id || "…"}</code>
                          </div>
                        )}
                      </div>
                    )}
                    {message ? (
                      channelPicker
                    ) : (
                      <div className="rust-route-mode">
                        <Button
                          type="button"
                          variant="secondary"
                          aria-pressed={sequence}
                          onClick={() =>
                            !sequence &&
                            change({
                              destination: "steps",
                              workflow: form.id ? form.id + "-flow" : "",
                            })
                          }
                        >
                          Build workflow
                        </Button>
                        {workflows.length > 0 && (
                          <Button
                            type="button"
                            variant="secondary"
                            aria-pressed={!sequence}
                            onClick={() =>
                              sequence &&
                              change({ destination: "existing", workflow: "" })
                            }
                          >
                            Use existing workflow
                          </Button>
                        )}
                      </div>
                    )}
                    {form.destination === "existing" ? (
                      <>
                        <RegistryChoice
                          required
                          label="Destination workflow"
                          options={options(workflows)}
                          placeholder="Choose workflow"
                          value={form.workflow}
                          change={(workflow) => change({ workflow })}
                        />
                        <small>
                          Verify that the workflow accepts the event payload
                          before enabling it.
                        </small>
                      </>
                    ) : (
                      <label>
                        New workflow ID
                        <TextField
                          required
                          maxLength={63}
                          placeholder="summarize-leads"
                          value={form.workflow}
                          onChange={(e) => change({ workflow: e.target.value })}
                        />
                      </label>
                    )}
                    {sequence && (
                      <WorkflowSteps
                        steps={steps}
                        update={(steps) => change({ steps })}
                        agents={agents}
                        project={available(inventory, "step-definition")}
                        message={message}
                        agentFields={fields}
                      />
                    )}
                  </>
                )}
                {creatingAgent && fields}
                {creatingAgent && channelPicker}
              </fieldset>
              <aside>
                <strong>{app.application}</strong>
                <small>
                  {app.workspace.environment} ·{" "}
                  {rights.checkout?.createRust
                    ? "Local checkout"
                    : "Source preview"}
                </small>
                <ol aria-label="Execution flow">
                  {input.kind === "route" && (
                    <>
                      <li>
                        <GitBranch />
                        {message
                          ? surfaces.length
                            ? surfaces.map(surfaceTitle).join(" or ") + " message"
                            : "Select surfaces"
                          : form.trigger === "schedule"
                            ? "Daily at " + form.time + " UTC"
                            : "Verified webhook"}
                      </li>
                      <li>
                        <Workflow />
                        {flow || "Workflow"}
                      </li>
                    </>
                  )}
                  {input.kind === "route" && start && <li><CirclePlay />{start.name}</li>}
                  {creatingAgent && (
                    <li>
                      <Bot />
                      {form.agent.name || "Agent"}{!message && " · Internal"}
                    </li>
                  )}
                  {sequence &&
                    steps.map((step, i) => (
                      <StepSummary
                        key={i}
                        step={step}
                        agent={form.agent.name}
                      />
                    ))}
                  {message && (
                    <li>
                      <MessageSquare />
                      Reply
                    </li>
                  )}
                  {input.kind === "route" && end && <li><Flag />{end.name}</li>}
                </ol>
                {sequence && steps.length === 0 && (
                  <p>
                    Choose Add step to define what happens after the trigger.
                  </p>
                )}
                {sequence && steps.length > 0 && !message && (
                  <p>The last step returns the workflow result.</p>
                )}
                <p>
                  Review the generated Rust before applying. Keep secrets out of
                  the form.
                </p>
              </aside>
            </form>
          )}
          {error && <div role="alert">{error}</div>}
          <div className="rust-footer">
            {review && !receipt ? (
              <Button
                disabled={busy}
                variant="ghost"
                onClick={() => {
                  show(undefined);
                  setError("");
                }}
              >
                Back to editor
              </Button>
            ) : (
              <Button disabled={busy} variant="ghost" onClick={close}>
                {receipt ? "Done" : "Close"}
              </Button>
            )}
            {error && !review && (
              <Button variant="secondary" onClick={() => void preview(true)}>
                Manual review
              </Button>
            )}
            {!review ? (
              <Button type="submit" form="rust-create-form" disabled={busy || (message && !surfaces.length)}>
                <Code2 size={16} />
                {busy ? "Preparing…" : "Review Rust"}
              </Button>
            ) : (
              !receipt &&
              !review.manual && (
                <Button disabled={busy} onClick={() => void apply()}>
                  {busy
                    ? "Confirming…"
                    : review.local
                      ? "Apply locally"
                      : "Open pull request"}
                </Button>
              )
            )}
          </div>
        </DialogContent>
      </Dialog>
    </>
  );
}
