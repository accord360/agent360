import { useEffect, useRef, useState } from "react";
import {
  Badge,
  Textarea,
  RegistryButton,
  NativeSelect,
  NativeSelectOption,
} from "@accord360/ui";
import {
  CirclePlay,
  Flag,
  GitFork,
  ListTree,
  Repeat,
  Combine,
  Reply,
  Bell,
  BellRing,
  Eye,
  Monitor,
  Hash,
} from "lucide-react";
import { api, type Builtin, type Item } from "../../api";
import { Presentation } from "../agents/ReactChat";

const icons: Record<string, typeof Reply> = {
  "sdk.start": CirclePlay,
  "sdk.end": Flag,
  "sdk.conditional": GitFork,
  "sdk.switch": ListTree,
  "sdk.iterator": Repeat,
  "sdk.collect": Combine,
  "sdk.reply": Reply,
  "sdk.notify": Bell,
  "sdk.notify-group": BellRing,
};
export function BuiltinIcon({ definition }: { definition: Builtin }) {
  const Icon = icons[definition.id] ?? Reply;
  return (
    <span className="kind-icon" data-kind="step">
      <Icon size={18} />
    </span>
  );
}
export function BuiltinBadge() {
  return (
    <Badge className="sdk-badge" variant="outline">
      Built-in
    </Badge>
  );
}
const modes: Record<string, string> = {
  auto: "Automatic",
  final_only: "Final message only",
  stream_required: "Streaming required",
};
const types: Record<string, string> = {
  Content: "Text or A2UI",
  Notice: "Addressed message",
  "Notice[]": "List of addressed messages",
  Reply: "Plain text and A2UI",
  NotificationResult: "Text, A2UI and delivery outcome",
  NotificationReport: "Text, A2UI and outcome per recipient",
  DeliveryOutcome: "Delivery outcome",
  FanOutReport: "Per-recipient report",
};
type SlackView = {
  text?: string;
  fallback?: string;
  blocks?: {
    type: string;
    text?: { text: string };
    elements?: { text?: { text: string } }[];
  }[];
};
function SlackPreview({ view }: { view: SlackView | null }) {
  if (!view) return <p>Unsupported on Slack</p>;
  return (
    <>
      {view.blocks?.length
        ? view.blocks.map((block, i) =>
            block.type === "actions" ? (
              block.elements?.map((b, j) => (
                <RegistryButton key={j} disabled variant="outline">
                  {b.text?.text}
                </RegistryButton>
              ))
            ) : (
              <div key={i}>{block.text?.text}</div>
            ),
          )
        : (view.fallback ?? view.text)}
      <details>
        <summary>Block Kit JSON</summary>
        <pre>{JSON.stringify(view, null, 2)}</pre>
      </details>
    </>
  );
}
function Preview() {
  const [format, choose] = useState("text"),
    [draft, write] = useState({ text: "", json: "" });
  const [result, show] = useState<{ web: unknown; slack: SlackView | null }>();
  const [error, fail] = useState(""),
    [pending, wait] = useState(false);
  const generation = useRef(0);
  const value = format === "text" ? draft.text : draft.json;
  function clear() {
    generation.current++;
    show(undefined);
    fail("");
    wait(false);
  }
  async function preview() {
    const id = ++generation.current;
    wait(true);
    fail("");
    show(undefined);
    try {
      const content = format === "text" ? value : JSON.parse(value);
      const data = await api<{ web: unknown; slack: SlackView | null }>({
        action: "message-preview",
        config: { content },
      });
      if (id === generation.current) show(data);
    } catch (e) {
      if (id === generation.current)
        fail(
          e instanceof SyntaxError
            ? "Enter valid JSON."
            : "Unable to preview this content. Check the message format and size.",
        );
    } finally {
      if (id === generation.current) wait(false);
    }
  }
  return (
    <section className="message-preview">
      <div className="step-line">
        <h3>Message preview</h3>
        <NativeSelect
          aria-label="Message format"
          value={format}
          onChange={(e) => {
            clear();
            choose(e.target.value);
          }}
        >
          <NativeSelectOption value="text">Plain text</NativeSelectOption>
          <NativeSelectOption value="json">A2UI JSON</NativeSelectOption>
        </NativeSelect>
      </div>
      <Textarea
        aria-label="Preview content"
        rows={3}
        value={value}
        placeholder={
          format === "text"
            ? "Write a message to preview…"
            : "Paste an A2UI 1.0 message with a fallback…"
        }
        onChange={(e) => {
          clear();
          write({ ...draft, [format]: e.target.value });
        }}
      />
      <div className="step-line">
        <small>Only you can see this preview. Nothing is sent.</small>
        <RegistryButton
          type="button"
          disabled={pending || !value.trim()}
          onClick={preview}
        >
          <Eye size={15} />
          {pending ? "Preparing…" : "Preview"}
        </RegistryButton>
      </div>
      {error && <p role="alert">{error}</p>}
      <div aria-live="polite">
        {result && (
          <div className="preview-pair">
            <div>
              <h4>
                <Monitor size={15} />
                Web chat
              </h4>
              <Presentation value={result.web} />
            </div>
            <div>
              <h4>
                <Hash size={15} />
                Slack
              </h4>
              <SlackPreview view={result.slack} />
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
export function BuiltinDetail({
  definition: b,
  catalog,
  select,
}: {
  definition: Builtin;
  catalog: Item[];
  select: (key: string) => void;
}) {
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    title.current?.focus();
  }, []);
  const boundary = b.category === "boundary";
  const uses = catalog.filter(i => boundary ? i.kind === "workflow" :
    i.origin === "sdk" && i.definition === b.id && i.version === b.version);
  return (
    <section className="panel editor sdk-detail">
      <header className="component-header">
        <BuiltinIcon definition={b} />
        <div>
          <h2 tabIndex={-1} ref={title} className="step-name">
            {b.name}
            <BuiltinBadge />
          </h2>
          <small>Agent360 SDK · Version {b.version} · Read-only</small>
        </div>
      </header>
      <dl>
        {[
          [
            boundary || b.category === "control" ? "Category" : "Audience",
            boundary ? "Workflow boundary" : b.category === "control" ? "Workflow control" : b.audience,
          ],
          [
            "Availability",
            b.available ? "Available" : b.reason || "Unavailable",
          ],
          ["Input", types[b.input] ?? b.input],
          ["Output", types[b.output] ?? b.output],
          [
            "Delivery",
            b.modes
              .map((mode) => modes[mode] ?? mode.replaceAll("_", " "))
              .join(" · "),
          ],
        ]
          .filter(([, value]) => value)
          .map(([title, value]) => (
            <div key={title}>
              <dt>{title}</dt>
              <dd>{value}</dd>
            </div>
          ))}
      </dl>
      {boundary ? (
        <p>Every workflow includes this SDK step. Its position is fixed and it does not count toward the step limit.</p>
      ) : b.category === "control" ? (
        <section>
          <h3>Placement settings</h3>
          <dl>
            {Object.entries(b.schema ?? {}).map(([key, v]) => (
              <div key={key}>
                <dt>{key}</dt>
                <dd>
                  {Array.isArray(v)
                    ? v.join(typeof v[0] === "number" ? " – " : " · ")
                    : String(v)}
                </dd>
              </div>
            ))}
          </dl>
          <p>Open a workflow usage to review or edit its settings.</p>
        </section>
      ) : (
        <Preview />
      )}
      <section>
        <h3>Workflow usage</h3>
        {uses.length ? (
          uses.map((i) => (
            <RegistryButton
              key={i.key}
              variant="outline"
              onClick={() => select(i.key)}
            >
              {boundary ? (i.name || i.id) : JSON.parse(i.id).join(" / ") + " · v" + i.version}
            </RegistryButton>
          ))
        ) : (
          <small>No workflows use this version yet.</small>
        )}
      </section>
    </section>
  );
}
