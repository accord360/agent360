import { useEffect, useRef, useState } from "react";
import { Button, Textarea } from "@accord360/ui";
import { Plus, ArrowUp, MessageSquare, Bot } from "lucide-react";
import { Presentation } from "./ReactChat";
import { published } from "../../api/playground";

type Turn = {
  text: string;
  event: string;
  answer?: React.ReactNode;
  error?: string;
};
type Reply = { id: string; content: unknown; status: string };
export function AgentChat({
  agent,
  displayName,
  model,
  visible,
  enabled,
}: {
  agent: string;
  displayName: string;
  model?: string | null;
  visible: boolean;
  enabled: boolean;
}) {
  const [thread, setThread] = useState(() => crypto.randomUUID());
  const [messages, setMessages] = useState<Turn[]>([]);
  const [input, setInput] = useState("");
  const [pending, setPending] = useState(false);
  const log = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (!visible) return;
    if (log.current) log.current.scrollTop = log.current.scrollHeight;
    if (!pending) field.current?.focus();
  }, [visible, messages, pending]);
  async function send(retry?: Turn) {
    const turn = retry ?? { text: input.trim(), event: crypto.randomUUID() };
    if (pending || !turn.text) return;
    if (
      !enabled ||
      !confirm(
        "Send to " +
          displayName +
          " using the published configuration? Live tools, memory writes, paid inference and deliveries can occur.",
      )
    )
      return;
    const previous = retry ? messages.slice(0, -1) : messages;
    setPending(true);
    setMessages([...previous, { ...turn, error: undefined }]);
    if (!retry) setInput("");
    try {
      const reply = await published<Reply>("playground", {
        agent,
        thread,
        event: turn.event,
        text: turn.text,
      });
      const answer =
        typeof reply.content === "string" ? (
          reply.content
        ) : reply.content == null ? (
          "Run status: " + reply.status
        ) : (
          <Presentation
            value={reply.content}
            onAction={async (token) => {
              if (
                enabled &&
                confirm(
                  "Confirm this live action? External effects and deliveries can occur.",
                )
              )
                await published("message-action", { token, thread });
            }}
          />
        );
      setMessages([...previous, { ...turn, error: undefined, answer }]);
    } catch (error) {
      setMessages([
        ...previous,
        {
          ...turn,
          error:
            error instanceof Error ? error.message : "Unable to send message.",
        },
      ]);
    } finally {
      setPending(false);
    }
  }
  if (!enabled)
    return visible ? (
      <p role="alert">Live confirmation is unavailable. Upgrade the harness.</p>
    ) : null;
  return (
    <div className="agent-chat" hidden={!visible}>
      <div className="chat-tools">
        <small>
          {model?.startsWith("fixture/")
            ? "Published · " + model + " · Real tools and memory"
            : (model || "Published configuration") +
              " · Tools can have real effects."}
        </small>
        <Button
          variant="secondary"
          disabled={pending}
          onClick={() => {
            setThread(crypto.randomUUID());
            setMessages([]);
            setInput("");
          }}
        >
          <Plus size={16} />
          New conversation
        </Button>
      </div>
      <div
        className="transcript"
        role="log"
        aria-label={"Conversation with " + agent}
        ref={log}
      >
        {!messages.length && (
          <div className="empty conversation-start">
            <span className="chat-emblem">
              <MessageSquare size={26} />
            </span>
            <strong>Chat with {displayName}</strong>
            <span>Send a message to start a new conversation.</span>
          </div>
        )}
        {messages.map((turn, i) => (
          <div key={turn.event}>
            <div className="bubble mine">
              <strong>You</strong>
              {turn.text}
            </div>
            {turn.answer !== undefined && (
              <div className="bubble">
                <strong>
                  <Bot size={16} />
                  {agent}
                </strong>
                {turn.answer}
              </div>
            )}
            {turn.error && (
              <div role="alert">
                {turn.error}{" "}
                {i === messages.length - 1 && (
                  <Button variant="secondary" onClick={() => void send(turn)}>
                    Retry
                  </Button>
                )}
              </div>
            )}
          </div>
        ))}
        {pending && <small>Waiting for {agent}…</small>}
      </div>
      <form
        className="composer"
        onSubmit={(e) => {
          e.preventDefault();
          void send();
        }}
      >
        <Textarea
          ref={field}
          rows={2}
          aria-label="Message"
          placeholder={"Message " + displayName}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (
              e.key === "Enter" &&
              !e.shiftKey &&
              !e.nativeEvent.isComposing
            ) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <Button
          type="submit"
          aria-label="Send"
          disabled={pending || !input.trim()}
          loading={pending}
        >
          <ArrowUp size={17} />
          <span>Send</span>
        </Button>
      </form>
      <small className="chat-hint">
        Enter to send · Shift + Enter for a new line
      </small>
    </div>
  );
}
