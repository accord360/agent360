import { useState } from "react";
import { RegistryCard, CardContent, RegistryButton } from "@accord360/ui";
type Node = {
  id: string;
  kind: string;
  text?: string;
  children?: Node[];
  token?: string;
};
function Control({
  node,
  onAction,
}: {
  node: Node;
  onAction?: (token: string) => Promise<void>;
}) {
  const [state, set] = useState("");
  return (
    <>
      <RegistryButton
        type="button"
        disabled={!onAction || !node.token || !!state}
        onClick={async () => {
          set("Sending…");
          try {
            if (!onAction || !node.token) return;
            await onAction(node.token);
            set("Submitted");
          } catch {
            set("Action unavailable");
          }
        }}
      >
        {node.children?.[0]?.text}
      </RegistryButton>
      <span role="status">{state}</span>
    </>
  );
}
export function Presentation({
  value,
  onAction,
}: {
  value: unknown;
  onAction?: (token: string) => Promise<void>;
}) {
  const message = value as {
    a2ui?: unknown[];
    text?: string;
    ui?: unknown;
  } | null;
  const paired =
    Array.isArray(message?.a2ui) && typeof message?.text === "string";
  const view = (paired ? message?.ui : value) as {
    root?: Node;
    fallback?: string;
    deleted?: boolean;
  } | null;
  function render(node: Node): React.ReactNode {
    const children = Array.isArray(node.children)
      ? node.children.map(render)
      : null;
    switch (node.kind) {
      case "Text":
        return (
          <span key={node.id} className="whitespace-pre-wrap break-words">
            {node.text}
          </span>
        );
      case "Card":
        return (
          <RegistryCard key={node.id}>
            <CardContent>{children}</CardContent>
          </RegistryCard>
        );
      case "Button":
        return (
          <Control key={node.id + node.token} node={node} onAction={onAction} />
        );
      case "Row":
      case "Column":
        return (
          <div
            key={node.id}
            className={
              node.kind === "Row"
                ? "flex flex-col gap-2 sm:flex-row sm:flex-wrap"
                : "flex flex-col gap-2"
            }
          >
            {children}
          </div>
        );
      default:
        return null;
    }
  }
  return view?.deleted ? null : view?.root &&
    typeof view.root.kind === "string" ? (
    render(view.root)
  ) : (
    <pre>
      {(paired ? message?.text : view?.fallback) ??
        JSON.stringify(value, null, 2)}
    </pre>
  );
}
