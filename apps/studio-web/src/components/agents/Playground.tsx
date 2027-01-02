import { useEffect, useRef, useState } from "react";
import { Link } from "@tanstack/react-router";
import {
  Bot,
  History,
  Plus,
  SendHorizontal,
  Square,
  Trash2,
  UserRound,
} from "lucide-react";
import Markdown from "react-markdown";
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
  conversationRequest,
  type Thread,
  type Library,
  type Submission,
} from "../../api/playground";
import { useSession } from "../Studio";
import "./Playground.css";

const message = (e: unknown) =>
  e instanceof Error ? e.message : "Unable to load the conversation.";

function time(seconds: number) {
  const date = new Date(seconds * 1000);
  return (
    <time dateTime={date.toISOString()} title={date.toLocaleString()}>
      {date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
    </time>
  );
}

export function Playground({ agent, name }: { agent: string; name: string }) {
  const { rights, query, go, visitTab } = useSession().editor;
  const theme = useThemeAttributes();
  const [library, list] = useState<Library>(),
    [thread, show] = useState<Thread>();
  const [text, type] = useState(""),
    [loading, load] = useState(true),
    [busy, work] = useState(false),
    [error, fail] = useState("");
  const [historyOpen, open] = useState(false);
  const [atEnd, bottom] = useState(true),
    [reload, refresh] = useState(0);
  const log = useRef<HTMLDivElement>(null),
    input = useRef<HTMLTextAreaElement>(null),
    scope = useRef(0);
  const last = thread?.turns.at(-1),
    pending = last?.status === "running" || last?.status === "stopping";
  const plan = thread?.plan ?? library?.plan;
  const model =
    plan?.identity.profiles?.eligible.find(
      (profile) => profile.value === plan.settings.model,
    )?.model ?? plan?.settings.model;
  const unavailable =
    !library?.external ||
    !plan?.provider ||
    !plan.models.includes(plan.settings.model);
  const stale =
    !!thread &&
    !!library &&
    JSON.stringify(thread.plan) !== JSON.stringify(library.plan);
  const full =
    !!thread && !!library && thread.turns.length >= library.max_turns;
  const disabled = busy || loading || pending || stale || unavailable || full;
  const command = <T,>(op: string, args: Record<string, unknown> = {}) =>
    agentTests<T>({ op, agent, ...args });
  function select(id?: string, turn?: string) {
    void go({
      to: "/agents",
      search: {
        ...query,
        thread: id,
        turn,
        side: turn ? "Published" : undefined,
      },
    });
  }
  function reset() {
    type("");
    open(false);
    bottom(true);
  }
  useEffect(() => {
    const key = ++scope.current;
    if (!rights.agent_tests) {
      show(undefined);
      list(undefined);
      reset();
      return;
    }
    load(true);
    if (!query.thread || query.thread !== thread?.id) fail("");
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
    if (disabled || !plan || !library) return;
    const body = retry?.text ?? text.trim();
    if (!body) return;
    const request = conversationRequest(
      body,
      thread?.turns.length ?? 0,
      retry?.event,
    );
    if (
      !confirm(
        "Send this message, the agent instructions and up to " +
          plan.history +
          " prior exchanges to " +
          model +
          " (" +
          plan.provider +
          ")? " +
          "Provider charges may apply. Tools are simulated. No Slack message will be sent.",
      )
    )
      return;
    const key = scope.current;
    await perform(async () => {
      const target = thread ?? (await command<Thread>("create"));
      if (key !== scope.current) return;
      if (JSON.stringify(plan) !== JSON.stringify(target.plan))
        throw Error("Configuration changed. Refresh before sending.");
      const args = { thread: target.id, request };
      let result: Thread;
      try {
        const ticket = await command<{ proof: string }>("confirm", args);
        if (key !== scope.current) return;
        if (!ticket.proof) throw Error("Confirmation is unavailable.");
        result = await command<Thread>("submit", {
          ...args,
          proof: ticket.proof,
        });
      } catch (e) {
        if (!thread && key === scope.current) {
          show(target);
          select(target.id);
        }
        throw e;
      }
      if (key !== scope.current) return;
      show(result);
      if (!retry) type("");
      bottom(true);
      select(result.id, request.event);
    });
  }

  function start() {
    reset();
    show(undefined);
    select();
    refresh((n) => n + 1);
  }
  if (!rights.agent_tests)
    return (
      <div className="workbench">
        <Button onClick={() => visitTab("Settings")}>Back to agent</Button>
        <p role="status">
          Private chat requires a compatible harness, full catalog, execute and
          preview access. Ask an administrator to check these permissions. No message was sent.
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
  if (!library || !plan)
    return (
      <section className="workbench">
        {loading ? (
          <div role="status">
            Loading conversations…
            <Skeleton className="h-24 w-full" />
            <Skeleton className="h-12 w-full" />
          </div>
        ) : (
          <>
            {alert}
            <p>Ask the project maintainer to check the agent’s web binding and Playground permissions.</p>
            <Button onClick={start}>Start over</Button>
          </>
        )}
      </section>
    );
  const history = (
    <div className="pg-stack">
      <Button variant="secondary" disabled={busy || loading} onClick={start}>
        <Plus size={16} /> New thread
      </Button>
      <h3>Recent threads</h3>
      {!library.items.length && (
        <small>Your conversations will appear here.</small>
      )}
      {library.items.map((item) => {
        const active = item.id === thread?.id;
        const count = active ? thread.turns.length : item.count;
        return (
          <button
            key={item.id}
            className="pg-thread"
            aria-current={active ? "page" : undefined}
            disabled={busy || loading}
            onClick={() => {
              reset();
              select(item.id);
            }}
          >
            <span>{item.title || "New conversation"}</span>
            <small>
              {count} {count === 1 ? "turn" : "turns"} ·{" "}
              {time(item.expires - library.retention)}
            </small>
          </button>
        );
      })}
      <small className="pg-retention">
        Private for {library.retention / 86400} days · {library.max_turns} turns
        per thread
      </small>
      {thread && (
        <Button
          variant="ghost"
          disabled={busy || pending || loading}
          onClick={() => {
            if (confirm("Delete this thread and its private history?"))
              void perform(async () => {
                await command("delete", { thread: thread.id });
                start();
              });
          }}
        >
          <Trash2 size={14} /> Delete thread
        </Button>
      )}
    </div>
  );
  return (
    <div className="pg">
      {alert}
      <div className="pg-layout">
        <aside className="pg-history" aria-label="Conversation history">
          {history}
        </aside>
        <div className="pg-chat">
          <Sheet open={historyOpen} onOpenChange={open}>
            <SheetTrigger asChild>
              <button className="pg-mobile-history" aria-label="Show threads">
                <History size={16} /> Threads
              </button>
            </SheetTrigger>
            <SheetContent
              {...theme}
              aria-describedby={undefined}
              className={theme.className + " pg-sheet"}
              side="left"
            >
              <SheetTitle>Threads</SheetTitle>
              {history}
            </SheetContent>
          </Sheet>
          <div
            ref={log}
            className="pg-log"
            role="region"
            tabIndex={0}
            aria-label={"Conversation with " + name}
            onScroll={(e) => {
              const l = e.currentTarget;
              bottom(l.scrollHeight - l.scrollTop - l.clientHeight < 48);
            }}
          >
            {loading ? (
              <p role="status">Loading history…</p>
            ) : !thread?.turns.length ? (
              <div className="pg-empty">
                <span className="pg-avatar">
                  <Bot size={25} />
                </span>
                <h2>{name}</h2>
                <p>
                  Start a private conversation. Messages stay out of connected
                  channels.
                </p>
              </div>
            ) : (
              thread.turns.map((t) => (
                <article key={t.request.event}>
                  <div className="pg-message">
                    <span className="pg-avatar pg-person">
                      <UserRound size={19} />
                    </span>
                    <div>
                      <div className="pg-author">
                        <strong>You</strong>
                        {time(t.started)}
                      </div>
                      <p className="pg-text">{t.request.text}</p>
                    </div>
                  </div>
                  {t.branches.map((b) => {
                    const current =
                      query.turn === t.request.event &&
                      (query.side
                        ? query.side === b.side
                        : b === t.branches[0]);
                    const probe =
                      !t.request.external &&
                      b.answer?.startsWith("Offline instruction probe");
                    return (
                      <section
                        className="pg-message"
                        key={b.id}
                        data-status={b.status}
                        aria-current={current ? "true" : undefined}
                      >
                        <span className="pg-avatar">
                          <Bot size={20} />
                        </span>
                        <div>
                          <div className="pg-author">
                            <strong>{name}</strong>
                            {time(t.started + (b.ms ?? 0) / 1000)}
                            {!t.request.external && (
                              <small>Offline fixture</small>
                            )}
                            {t.request.mode !== "published" && (
                              <small>{b.side}</small>
                            )}
                            {rights.traces && (
                              <Link
                                to="/runs/$runId"
                                params={{ runId: "test-" + b.id }}
                                search={{
                                  component: query.component,
                                  thread: thread.id,
                                  turn: t.request.event,
                                  side: b.side,
                                }}
                              >
                                View run
                              </Link>
                            )}
                          </div>
                          <div className="pg-answer">
                            {probe ? (
                              <p>Offline preview. No model was called.</p>
                            ) : b.answer ? (
                              <Markdown
                                skipHtml
                                disallowedElements={["img", "a"]}
                                unwrapDisallowed
                              >
                                {b.answer}
                              </Markdown>
                            ) : (
                              <p>
                                {b.status === "running"
                                  ? "Thinking…"
                                  : "No reply"}
                              </p>
                            )}
                          </div>
                          {b.reason && <p className="pg-warning">{b.reason}</p>}
                        </div>
                      </section>
                    );
                  })}
                  {["failed", "interrupted", "stopped"].includes(t.status) && (
                    <div role="alert">
                      {t.status === "stopped"
                        ? "Stopped."
                        : t.status === "interrupted"
                          ? "Reply interrupted."
                          : "Reply failed."}{" "}
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={disabled}
                        onClick={() => void submit(t.request)}
                      >
                        Retry
                      </Button>
                    </div>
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
            {unavailable ? (
              <p role="alert">
                Model access is unavailable. Check the agent’s profile and the
                host’s Playground inference permission.
              </p>
            ) : stale || full ? (
              <p role="alert">
                {full
                  ? "Thread limit reached."
                  : "The agent configuration changed."}{" "}
                Start a new thread to continue.
              </p>
            ) : null}
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void submit();
              }}
            >
              <Textarea
                ref={input}
                rows={2}
                aria-label="Message"
                placeholder={"Message " + name}
                value={text}
                disabled={busy || loading || unavailable || stale || full}
                onChange={(e) => type(e.target.value)}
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
                  disabled={busy || last.status === "stopping"}
                  onClick={() =>
                    void perform(async () => {
                      const key = scope.current;
                      const stopped = await command<Thread>("stop", {
                        thread: thread.id,
                        event: last.request.event,
                      });
                      if (key === scope.current) show(stopped);
                    })
                  }
                >
                  <Square size={14} /> Stop
                </Button>
              ) : (
                <Button
                  type="submit"
                  aria-label="Send message"
                  size="sm"
                  disabled={!text.trim() || disabled}
                >
                  <SendHorizontal size={17} />
                </Button>
              )}
            </form>
            <small role="status">
              {pending
                ? last?.status === "stopping"
                  ? "Stop requested"
                  : (last.branches
                      .find((b) => b.status === "running")
                      ?.events.at(-1)?.stage ?? "Waiting for a reply…")
                : unavailable
                  ? "Sending unavailable"
                  : model}
              {" · "}Private history · Simulated tools
            </small>
          </div>
        </div>
      </div>
    </div>
  );
}
