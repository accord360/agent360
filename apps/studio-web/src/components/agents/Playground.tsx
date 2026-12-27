import { useEffect, useRef, useState } from "react";
import { Link } from "@tanstack/react-router";
import {
  ArrowLeft,
  ArrowUp,
  Bot,
  History,
  Plus,
  SlidersHorizontal,
  Square,
  Trash2,
  FlaskConical,
} from "lucide-react";
import {
  Button,
  Textarea,
  Skeleton,
  Sheet,
  SheetTrigger,
  useThemeAttributes,
  SheetContent,
  SheetTitle,
} from "@accord360/ui";
import {
  agentTests,
  AccessLost,
  observe,
  type Settings,
  type Thread,
  type Library,
  type Mode,
  type Submission,
  type Branch,
} from "../../api/playground";
import { useSession } from "../Studio";
import { ModelSelector, canTest, modelLabel } from "./ModelSelector";
import { Evidence } from "./ReplyEvidence";
import "./Playground.css";

const message = (e: unknown) =>
  e instanceof Error ? e.message : "Unable to load the test.";
export function Playground({ agent, name }: { agent: string; name: string }) {
  const {
    app,
    rights,
    query,
    go,
    visitTab,
    setInstructions,
    setEditing,
    setModel,
    unsaved,
    prompt,
  } = useSession().editor;
  const theme = useThemeAttributes();
  const [library, list] = useState<Library>(),
    [thread, show] = useState<Thread>();
  const [mode, choose] = useState<Mode>("published"),
    [draft, edit] = useState<Settings>(),
    [text, type] = useState("");
  const [external, connect] = useState(false),
    [loading, load] = useState(true),
    [busy, work] = useState(false),
    [error, fail] = useState("");
  const [panel, open] = useState(""),
    [collapsed, collapse] = useState(false),
    [inspect, expand] = useState(true);
  const [atEnd, bottom] = useState(true),
    [reload, refresh] = useState(0);
  const log = useRef<HTMLDivElement>(null),
    input = useRef<HTMLTextAreaElement>(null),
    scope = useRef(0);
  const last = thread?.turns.at(-1),
    pending = last?.status === "running" || last?.status === "stopping";
  const selected =
    thread?.turns.find((t) => t.request.event === query.turn) ?? last;
  const reply =
    selected?.branches.find((b) => b.side === query.side) ??
    selected?.branches[0];
  const plan = thread?.plan ?? library?.plan,
    settings = draft ?? plan?.settings;
  const unavailable =
    !!plan &&
    !!settings &&
    !canTest(mode, plan.settings.model, settings.model, plan.models);
  const stale =
    !!thread &&
    !!library &&
    JSON.stringify(thread.plan) !== JSON.stringify(library.plan);
  const command = <T,>(op: string, args: Record<string, unknown> = {}) =>
    agentTests<T>({ op, agent, ...args });
  function select(id?: string, turn?: string, side?: string, replace = false) {
    void go({
      to: "/agents",
      search: { ...query, thread: id, turn, side },
      replace,
    });
  }
  function pick(event: string, b: Branch) {
    select(thread?.id, event, b.side, true);
    expand(true);
    requestAnimationFrame(() =>
      document
        .querySelector(".pg-inspector .pg-evidence")
        ?.scrollIntoView({ block: "nearest" }),
    );
    if (matchMedia("(max-width:1099px)").matches) open("details");
  }
  function reset() {
    edit(undefined);
    choose("published");
    connect(false);
    type("");
    open("");
    bottom(true);
  }
  useEffect(() => {
    const key = ++scope.current;
    if (!rights.agent_tests) return;
    load(true);
    if (!query.thread || query.thread !== thread?.id) fail("");
    connect(false);
    Promise.all([
      command<Library>("list"),
      query.thread
        ? command<Thread>("read", { thread: query.thread })
        : undefined,
    ])
      .then(([data, t]) => {
        if (key !== scope.current) return;
        list(data);
        show(t);
      })
      .catch((e) => {
        if (key === scope.current) {
          show(undefined);
          list(undefined);
          fail(message(e));
        }
      })
      .finally(() => {
        if (key === scope.current) {
          if (query.thread && query.turn) {
            requestAnimationFrame(() => {
              if (key === scope.current)
                log.current
                  ?.querySelector('[aria-current="true"]')
                  ?.scrollIntoView({ block: "nearest" });
            });
          }
          load(false);
          work(false);
        }
      });
    return () => {
      scope.current++;
    };
  }, [query.thread, reload, rights.agent_tests]);
  useEffect(() => {
    if (!pending || !thread || !last || loading) return;
    const ctl = new AbortController();
    observe(agent, thread.id, last.request.event, ctl.signal, (t) => {
      if (!ctl.signal.aborted) show(t);
    }).catch((e) => {
      if (ctl.signal.aborted) return;
      if (e instanceof AccessLost) {
        scope.current++;
        list(undefined);
        show(undefined);
        reset();
        work(false);
      }
      fail(message(e));
    });
    return () => ctl.abort();
  }, [thread?.id, last?.request.event, pending, loading]);
  useEffect(() => {
    if (!atEnd || !log.current) return;
    const node = log.current;
    const follow = () => {
      node.scrollTop = node.scrollHeight;
    };
    follow();
    const resizing = new ResizeObserver(follow);
    resizing.observe(node);
    return () => resizing.disconnect();
  }, [thread, atEnd, loading]);
  async function perform(action: () => Promise<void>) {
    if (busy) return;
    const key = scope.current;
    work(true);
    fail("");
    try {
      await action();
    } catch (e) {
      if (key === scope.current) fail(message(e));
    } finally {
      if (key === scope.current) work(false);
    }
  }
  async function submit(retry?: Submission) {
    if (
      !settings ||
      !plan ||
      !library ||
      pending ||
      stale ||
      busy ||
      loading ||
      unavailable ||
      (mode !== "published" && !settings.instructions.trim())
    )
      return;
    const body = retry?.text ?? text.trim();
    if (!body) return;
    const request: Submission = {
      event: crypto.randomUUID(),
      text: body,
      mode,
      revision: thread?.turns.length ?? 0,
      draft: mode === "published" ? undefined : settings,
      external,
      retry: retry?.event,
    };
    if (
      external &&
      !confirm(
        "Send instructions, test history and this message to " +
          plan.provider +
          " for " +
          (mode === "compare" ? "two requests" : "one request") +
          "? Provider charges may apply. Tools stay mocked.",
      )
    )
      return;
    const key = scope.current;
    await perform(async () => {
      const target = thread ?? (await command<Thread>("create"));
      if (key !== scope.current) return;
      if (JSON.stringify(plan) !== JSON.stringify(target.plan))
        throw Error("Configuration changed. Refresh before testing.");
      const args = { thread: target.id, request };
      const ticket = external
        ? await command<{ proof: string }>("confirm", args)
        : undefined;
      if (key !== scope.current) return;
      let result: Thread;
      try {
        result = await command<Thread>("submit", {
          ...args,
          proof: ticket?.proof,
        });
      } catch (e) {
        if (!thread && key === scope.current) {
          // Keep a newly created test and the unsent draft available for recovery.
          show(target);
          select(target.id);
        }
        throw e;
      }
      if (key !== scope.current) return;
      show(result);
      type("");
      bottom(true);
      connect(false);
      select(
        result.id,
        request.event,
        mode === "published" ? "Published" : "Draft",
      );
    });
  }
  if (!rights.agent_tests)
    return (
      <div className="workbench">
        <Button onClick={() => visitTab("Settings")}>Back to agent</Button>
        <p role="status">
          Isolated testing requires an updated harness, full catalog, execute
          and preview access. No message was sent.
        </p>
      </div>
    );
  const alert = error && (
    <div role="alert">
      {error}{" "}
      <Button
        size="sm"
        variant="secondary"
        onClick={() => refresh((n) => n + 1)}
      >
        Reconnect
      </Button>
    </div>
  );
  if (!library || !plan || !settings)
    return (
      <section className="workbench">
        <Button variant="ghost" onClick={() => visitTab("Settings")}>
          ← {name}
        </Button>
        {loading ? (
          <div role="status">
            Loading private tests…
            <Skeleton className="h-24 w-full" />
            <Skeleton className="h-12 w-full" />
          </div>
        ) : (
          <>
            {alert}
            <p>Check the web binding and developer test configuration.</p>
            <Button
              onClick={() => {
                select();
                refresh((n) => n + 1);
              }}
            >
              Start over
            </Button>
          </>
        )}
      </section>
    );
  const example = plan.scenario;
  const history = (
    <div className="pg-stack">
      <Button
        variant="secondary"
        disabled={busy}
        onClick={() => {
          reset();
          show(undefined);
          select();
          refresh((n) => n + 1);
        }}
      >
        <Plus size={16} />
        New thread
      </Button>
      <h3>Recent tests</h3>
      {!library.items.length && (
        <small>Send a message to start your first test.</small>
      )}
      {library.items.map((t) => (
        <button
          key={t.id}
          className="pg-thread"
          aria-current={t.id === thread?.id ? "page" : undefined}
          disabled={busy}
          onClick={() => {
            reset();
            select(t.id);
          }}
        >
          <span>{t.title || "Empty test"}</span>
          <small>
            {(t.id === thread?.id ? thread.turns.length : t.count) === 1
              ? "1 turn"
              : (t.id === thread?.id ? thread.turns.length : t.count) +
                " turns"}{" "}
            ·{" "}
            {new Date(
              (t.expires - library.retention) * 1000,
            ).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
          </small>
        </button>
      ))}
      <small>
        Private · {library.retention / 86400} days · {library.max_turns} turns
        per thread
      </small>
      {thread && (
        <Button
          variant="ghost"
          disabled={busy || pending}
          onClick={() => {
            if (confirm("Delete this test and its private history?"))
              void perform(async () => {
                await command("delete", { thread: thread.id });
                reset();
                select();
              });
          }}
        >
          <Trash2 size={14} />
          Delete thread
        </Button>
      )}
    </div>
  );
  const changed =
    settings.instructions !== plan.settings.instructions ||
    settings.model !== plan.settings.model;
  const details = (
    <div className="pg-stack">
      <h3>Instructions & model</h3>
      <small>
        {plan.release} · Generation {plan.generation}
      </small>
      <ModelSelector
        label="Test model"
        profiles={plan.identity.profiles}
        choices={plan.models}
        model={mode === "published" ? plan.settings.model : settings.model}
        disabled={mode === "published" || busy || pending}
        select={(id) => {
          connect(false);
          edit({ ...settings, model: id });
        }}
      />
      <Textarea
        aria-label="Test instructions"
        rows={7}
        value={
          mode === "published"
            ? plan.settings.instructions
            : settings.instructions
        }
        readOnly={mode === "published" || busy || pending}
        onChange={(e) => {
          connect(false);
          edit({ ...settings, instructions: e.target.value });
        }}
      />
      {mode === "published" ? (
        library.edit && (
          <Button
            variant="secondary"
            onClick={() => {
              connect(false);
              choose("compare");
            }}
          >
            Edit a draft
          </Button>
        )
      ) : (
        <>
          {example && (
            <Button
              variant="ghost"
              disabled={
                busy ||
                pending ||
                settings.instructions.includes(example.instruction)
              }
              onClick={() => {
                connect(false);
                edit({
                  ...settings,
                  instructions:
                    settings.instructions.trim() +
                    "\n" +
                    example.instruction +
                    ".",
                });
              }}
            >
              + {example.instruction}
            </Button>
          )}
          {changed ? (
            <>
              <details>
                <summary>Review differences</summary>
                <small>
                  Published ·{" "}
                  {modelLabel(plan.settings.model, plan.identity.profiles)}
                </small>
                <pre>{plan.settings.instructions}</pre>
                <small>
                  Draft · {modelLabel(settings.model, plan.identity.profiles)}
                </small>
                <pre>{settings.instructions}</pre>
              </details>
              <Button
                variant="secondary"
                disabled={
                  stale ||
                  busy ||
                  pending ||
                  !plan.models.includes(settings.model) ||
                  unsaved ||
                  !prompt ||
                  (!rights.edit && !rights.checkout?.writable)
                }
                onClick={() => {
                  setInstructions({ text: settings.instructions });
                  setModel(settings.model);
                  setEditing(true);
                  visitTab("Instructions");
                }}
              >
                Open in editor
              </Button>
              <small>
                {unsaved
                  ? "Finish your current editor changes first."
                  : !rights.edit && !rights.checkout?.writable
                    ? "Editor access required. This test stays private."
                    : "Review instructions in the editor and model changes in Settings. No automatic publication."}
              </small>
            </>
          ) : (
            <small>Change the draft to test another version.</small>
          )}
        </>
      )}
      <small>
        Context · {plan.history} exchanges · {plan.tools.length} assigned{" "}
        {plan.tools.length === 1 ? "tool" : "tools"}
      </small>
      {library.external && (
        <label>
          <input
            type="checkbox"
            disabled={busy || pending}
            checked={external}
            onChange={(e) => connect(e.target.checked)}
          />{" "}
          Use {plan.provider} once · may incur charges
        </label>
      )}
      {selected && reply && thread && (
        <>
          <h3>Selected reply</h3>
          <Evidence
            thread={thread}
            branch={reply}
            turn={selected}
            trace={rights.traces}
          />
          {rights.traces && (
            <Link
              to="/runs/$runId"
              params={{ runId: "test-" + reply.id }}
              search={{
                component: query.component,
                thread: thread.id,
                turn: selected.request.event,
                side: reply.side,
              }}
            >
              View run details →
            </Link>
          )}
          {selected.request.draft && library.edit && (
            <Button
              variant="secondary"
              onClick={() => {
                connect(false);
                choose("compare");
                edit(selected.request.draft);
              }}
            >
              Load tested draft
            </Button>
          )}
          {selected.branches.length === 2 && reply.status === "completed" && (
            <Button
              variant="secondary"
              disabled={busy || pending}
              onClick={() =>
                void perform(async () => {
                  const fork = await command<Thread>("fork", {
                    thread: thread.id,
                    run: reply.id,
                  });
                  reset();
                  select(fork.id);
                })
              }
            >
              Continue from {reply.side}
            </Button>
          )}
        </>
      )}
    </div>
  );
  const drawer = (kind: string, title: string, content: React.ReactNode) => (
    <Sheet open={panel === kind} onOpenChange={(v) => open(v ? kind : "")}>
      <SheetTrigger asChild>
        <button className={"pg-mobile-" + kind} aria-label={title}>
          {kind === "history" ? (
            <History size={18} />
          ) : (
            <SlidersHorizontal size={18} />
          )}
        </button>
      </SheetTrigger>
      <SheetContent
        {...theme}
        aria-describedby={undefined}
        className={theme.className + " pg-sheet"}
        side={kind === "history" ? "left" : "right"}
      >
        <SheetTitle>{title}</SheetTitle>
        {content}
      </SheetContent>
    </Sheet>
  );
  return (
    <div className="pg">
      <header className="pg-bar">
        <Button variant="ghost" size="sm" onClick={() => visitTab("Settings")}>
          <ArrowLeft size={16} />
          {name}
        </Button>
        <strong>Playground</strong>
        <span className="pg-safe">
          <FlaskConical size={14} />
          Isolated test
        </span>
        <small>
          {app.application} · {app.workspace.environment}
        </small>
      </header>
      {alert}
      {unavailable && (
        <p role="alert">Review unavailable model settings before testing.</p>
      )}
      {stale && (
        <p role="alert">
          This thread uses an older version. Copy your draft and start a new
          thread.
        </p>
      )}
      <div className="pg-layout">
        {!collapsed && <aside className="pg-history">{history}</aside>}
        <main className="pg-chat">
          <div className="pg-controls">
            <button
              className="pg-wide-history"
              aria-label="Toggle threads"
              aria-expanded={!collapsed}
              onClick={() => collapse(!collapsed)}
            >
              <History size={18} />
            </button>
            {drawer("history", "Test threads", history)}
            <div className="pg-modes" role="group" aria-label="Test version">
              {(["published", "draft", "compare"] as const).map((m) => (
                <button
                  key={m}
                  disabled={
                    pending || busy || (!library.edit && m !== "published")
                  }
                  aria-pressed={mode === m}
                  onClick={() => {
                    choose(m);
                    connect(false);
                    if (m !== "published") {
                      expand(true);
                      if (matchMedia("(max-width:1099px)").matches)
                        open("details");
                    }
                  }}
                >
                  {m[0].toUpperCase() + m.slice(1)}
                </button>
              ))}
            </div>
            <button
              className="pg-wide-details"
              aria-label="Toggle inspector"
              aria-expanded={inspect}
              onClick={() => expand(!inspect)}
            >
              <SlidersHorizontal size={18} />
            </button>
            {drawer("details", "Test details", details)}
          </div>
          <div
            ref={log}
            className="pg-log"
            role="region"
            tabIndex={0}
            aria-label="Test conversation"
            onScroll={(e) => {
              const l = e.currentTarget;
              bottom(l.scrollHeight - l.scrollTop - l.clientHeight < 48);
            }}
          >
            {loading ? (
              <p role="status">Loading history…</p>
            ) : !thread?.turns.length ? (
              <div className="pg-empty">
                <span>
                  <Bot size={30} />
                </span>
                <h2>Test {name}</h2>
                <p>
                  Try a conversation here without changing live memory or
                  sending messages to connected channels.
                </p>
                {example && (
                  <Button
                    variant="secondary"
                    onClick={() => {
                      connect(false);
                      type(example.first);
                      input.current?.focus();
                    }}
                  >
                    Try the qualification example
                  </Button>
                )}
              </div>
            ) : (
              thread.turns.map((t) => (
                <article key={t.request.event}>
                  <div className="pg-user">{t.request.text}</div>
                  {t.branches.length === 2 && (
                    <div className="pg-sides">
                      {t.branches.map((b) => (
                        <button
                          key={b.id}
                          aria-pressed={
                            (selected === t
                              ? reply?.side
                              : t.branches[0].side) === b.side
                          }
                          onClick={() =>
                            select(thread.id, t.request.event, b.side, true)
                          }
                        >
                          {b.side}
                        </button>
                      ))}
                    </div>
                  )}
                  <div className="pg-replies">
                    {t.branches.map((b) => (
                      <section
                        key={b.id}
                        aria-current={reply?.id === b.id ? "true" : undefined}
                        data-visible={
                          selected === t
                            ? reply?.id === b.id
                            : b === t.branches[0]
                        }
                      >
                        <strong>{b.side}</strong> <small>{b.status}</small>
                        <p>
                          {b.answer ??
                            (b.status === "running" ? "Working…" : "No answer")}
                        </p>
                        {b.reason && <p className="pg-warning">{b.reason}</p>}
                        <footer>
                          <button onClick={() => pick(t.request.event, b)}>
                            Inspect
                          </button>
                          <small>
                            {b.ms != null && b.ms + " ms · "}
                            {b.tools.length > 0 &&
                              b.tools.length + " mocked · "}
                            {t.request.external
                              ? "External model"
                              : "Offline fixture"}
                          </small>
                        </footer>
                      </section>
                    ))}
                  </div>
                  {["failed", "interrupted", "stopped"].includes(t.status) && (
                    <p role="alert">
                      {t.status === "stopped"
                        ? "Test stopped."
                        : t.status === "interrupted"
                          ? "Test interrupted. No automatic retry."
                          : "Incomplete test."}{" "}
                      <Button
                        variant="ghost"
                        disabled={pending || busy || unavailable || stale}
                        onClick={() => void submit(t.request)}
                      >
                        Retry with current settings
                      </Button>
                    </p>
                  )}
                </article>
              ))
            )}
          </div>
          {!atEnd && (
            <Button size="sm" variant="ghost" onClick={() => bottom(true)}>
              Latest reply ↓
            </Button>
          )}
          <div className="pg-bottom">
            {example && last && !pending && (
              <button
                className="pg-suggestion"
                onClick={() => {
                  connect(false);
                  type(example.follow_up);
                  input.current?.focus();
                }}
              >
                {example.follow_up}
              </button>
            )}
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void submit();
              }}
            >
              <Textarea
                ref={input}
                rows={2}
                aria-label="Test message"
                placeholder={"Message " + name + "…"}
                value={text}
                disabled={busy || loading}
                onChange={(e) => {
                  connect(false);
                  type(e.target.value);
                }}
                onKeyDown={(e) => {
                  if (
                    e.key === "Enter" &&
                    !e.shiftKey &&
                    !e.nativeEvent.isComposing
                  ) {
                    e.preventDefault();
                    void submit();
                  }
                }}
              />
              {pending && thread && last ? (
                <Button
                  type="button"
                  size="sm"
                  disabled={last.status === "stopping"}
                  onClick={() =>
                    void perform(async () =>
                      show(
                        await command("stop", {
                          thread: thread.id,
                          event: last.request.event,
                        }),
                      ),
                    )
                  }
                >
                  <Square size={14} />
                  Stop
                </Button>
              ) : (
                <Button
                  type="submit"
                  aria-label="Send test message"
                  size="sm"
                  disabled={
                    !text.trim() ||
                    busy ||
                    stale ||
                    loading ||
                    unavailable ||
                    (mode !== "published" && !settings.instructions.trim())
                  }
                >
                  <ArrowUp size={17} />
                </Button>
              )}
            </form>
            <small role="status">
              {pending
                ? last?.status === "stopping"
                  ? "Stop requested"
                  : (last.branches
                      .find((b) => b.status === "running")
                      ?.events.at(-1)?.stage ?? "Running test…")
                : external
                  ? "External inference · results can vary"
                  : "Offline fixture"}{" "}
              · Mock tools ·{" "}
              {mode === "compare"
                ? "Two independent results"
                : "Private memory"}
            </small>
          </div>
        </main>
        {inspect && <aside className="pg-inspector">{details}</aside>}
      </div>
    </div>
  );
}
