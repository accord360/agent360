import {
  NativeSelect,
  NativeSelectOption,
  RegistryButton,
} from "@accord360/ui";
import type { Rights } from "../../api";

const label = (name: string) => (name === "References" ? "Where used" : name);

export function AgentNavigation({
  tabs,
  active,
  visit,
}: {
  tabs: string[];
  active: string;
  visit: (tab: string) => void;
}) {
  return (
    <nav className="agent-nav" aria-label="Agent destinations">
      <div className="agent-destinations">
        {tabs.map((name) => (
          <RegistryButton
            key={name}
            variant="ghost"
            aria-current={name === active ? "page" : undefined}
            onClick={() => visit(name)}
          >
            {label(name)}
          </RegistryButton>
        ))}
      </div>
      <div className="agent-picker">
        <NativeSelect
          aria-label="Agent destination"
          value={active}
          onChange={(e) => visit(e.target.value)}
        >
          {tabs.map((name) => (
            <NativeSelectOption value={name} key={name}>
              {label(name)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
    </nav>
  );
}

export function AgentAccess({
  tab,
  rights,
  mapped,
  review,
  rust,
}: {
  tab: string;
  rights: Rights;
  mapped: boolean;
  review: () => void;
  rust?: boolean;
}) {
  const action = (
    {
      Settings: "settings",
      Instructions: "instructions",
      Tools: "tool assignments",
      Surfaces: "surfaces",
      Versions: "a restore",
    } as Record<string, string>
  )[tab];
  if (!action) return null;
  if (rights.linked)
    return (
      <p className="agent-note">
        {tab === "Versions"
          ? "Restoring a version requires"
          : "Changes to " + action + " require"}{" "}
        source review before deployment.{" "}
        {mapped && tab === "Instructions" ? "Review the mapped prompt below." : mapped ? (
          <RegistryButton variant="outline" onClick={review}>
            {tab === "Settings" && rust ? "Review agent Rust files" : "Open source review"}
          </RegistryButton>
        ) : (
          "Ask a project maintainer to review the change."
        )}
      </p>
    );
  const missing = (["edit", "preview", "publish"] as const).filter(
    (key) => !rights[key],
  );
  if (!missing.length) return null;
  const editor = tab === "Settings" || tab === "Instructions";
  return (
    <div className="agent-note">
      {editor ? (
        <>
          {!rights.edit && <p>Editing {action} requires edit permission.</p>}
          {!rights.preview && (
            <p>Previewing a draft requires preview permission.</p>
          )}
          {!rights.publish && (
            <p>
              Publishing {action} requires publish permission.
              {rights.edit &&
                rights.preview &&
                " You can still review editable drafts."}
            </p>
          )}
        </>
      ) : (
        <p>
          {tab === "Versions" ? "Restoring a version" : "Changing " + action}{" "}
          requires edit, preview and publish access.
        </p>
      )}
      Ask an administrator for {missing.join(", ")} permission.
    </div>
  );
}
