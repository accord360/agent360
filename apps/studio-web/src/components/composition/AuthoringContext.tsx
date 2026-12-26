import { Link } from "@tanstack/react-router";
import type { App, Detail, Item, Rights } from "../../api";
import { title } from "../../triggeredWorkflows";
import "./AuthoringContext.css";

type Props = {
  app: App;
  rights: Rights;
  selected: string;
  detail: Detail;
  tab: string;
  items: Item[];
};
const name = (key: string) => title(key.slice(key.indexOf("/") + 1));
export function AuthoringContext({
  app,
  rights,
  selected,
  detail,
  tab,
  items,
}: Props) {
  const sources = app.sources?.entries;
  const eligible = rights.full_catalog && rights.read;
  if (!eligible || !sources || !Object.hasOwn(sources, selected)) return null;
  const source = (owner: string | undefined, label: string) =>
    owner && rights.checkout?.paths[owner]?.length && sources[owner] ? (
      <Link to="/components" search={{ component: owner }}>
        {label}
      </Link>
    ) : null;
  const registered = sources[selected];
  const dependency = (key: string, prefix: string) =>
    sources[key]?.dependencies.find(
      (k) => k.startsWith(prefix + "/") && Object.hasOwn(sources, k),
    );
  if (selected.startsWith("agent/")) {
    const memory = dependency(selected, "memory-policy");
    const fields = memory ? sources[memory].schema?.properties : null;
    const facts = fields?.memory_tools?.const;
    const access = registered.memory_access;
    const profile = dependency("model/" + detail.component.id, "model-choice");
    const channels = detail.destinations?.filter((d) => d.attached);
    if (tab === "Surfaces")
      return (
        <section className="owner-context">
          <h3>Channel settings</h3>
          <p>
            The agent selects channels. Each channel controls its transport.
          </p>
          {source(selected, "Review agent choices")}
          {channels?.map((c) => (
            <span key={c.key}>
              {source(
                dependency(c.key, "surface"),
                "Review " + title(c.name) + " transport",
              )}
            </span>
          ))}
        </section>
      );
    if (tab !== "Settings" && tab !== "Tools") return null;
    if (tab === "Tools" && !facts) return null;
    return (
      <section className="owner-context" aria-label="Agent configuration">
        {tab === "Settings" && (
          <>
            <h3>Running configuration</h3>
            <dl>
              {profile && (
                <div>
                  <dt>Model profile</dt>
                  <dd>
                    {name(profile)} {source(profile, "Review profile")}
                  </dd>
                </div>
              )}
              {channels && (
                <div>
                  <dt>Channels</dt>
                  <dd>
                    {channels
                      .map(
                        (c) => title(c.name) + (c.enabled ? "" : " (disabled)"),
                      )
                      .join(", ") || "None attached"}
                  </dd>
                </div>
              )}
              {memory && (
                <div>
                  <dt>Agent memory</dt>
                  <dd>
                    {name(memory)} {source(memory, "Review memory")}
                  </dd>
                </div>
              )}
              {Number.isSafeInteger(fields?.history?.const) && (
                <div>
                  <dt>History</dt>
                  <dd>
                    {fields.history.const} messages
                    {fields.thread_scoped?.const ? " in this thread" : ""}
                  </dd>
                </div>
              )}
              {fields && !facts && (
                <div>
                  <dt>Long-term memory</dt>
                  <dd>
                    {fields.retention_seconds?.const ||
                    fields.working_retention_seconds?.const
                      ? "Configured separately"
                      : "Off"}
                  </dd>
                </div>
              )}
            </dl>
          </>
        )}
        {facts?.source === "AgentMemory" &&
          memory &&
          access &&
          access.memory === facts.memory && (
            <>
              <h3>Long-term memory tools</h3>
              <p>
                Provided by {name(memory)} · Saved facts are private to this
                project, user, agent and thread.
              </p>
              {(["recall", "store"] as const)
                .filter((op) => facts.tools.includes(op))
                .map((op) => (
                  <p key={op}>
                    <b>{title(op)}</b> ·{" "}
                    {op === "store"
                      ? "Write after a successful reply"
                      : "Read saved facts"}{" "}
                    ·{" "}
                    {!access.allowed_by_policy.includes(op)
                      ? "Blocked by tool policy"
                      : !access.authority_available
                        ? "Unavailable on this host"
                        : "Requires permission on each call"}
                  </p>
                ))}
              <small>
                Retention {facts.retention_seconds} seconds · Up to{" "}
                {facts.max_entries} entries
              </small>
            </>
          )}
      </section>
    );
  }
  if (!["Settings", "References"].includes(tab)) return null;
  const routes = items.filter(
    (r) =>
      r.kind === "route" &&
      r.trigger &&
      r.destination &&
      [r.key, r.trigger, r.destination].includes(selected) &&
      sources[r.key] &&
      items.some((i) => i.key === r.trigger) &&
      items.some((i) => i.key === r.destination),
  );
  const calls = detail.graph?.nodes.filter(
    (n) =>
      n.targets.some((k) => k.startsWith("agent/")) ||
      n.reply ||
      sources[n.key]?.dependencies.includes("step-definition/sdk.reply"),
  );
  if (!routes.length && !calls?.length) return null;
  return (
    <section className="owner-context" aria-label="Workflow relationships">
      {routes.length > 0 && (
        <>
          <h3>Where used</h3>
          {routes.map((r) => (
            <div key={r.key} className="route-owners">
              <div>
                <Link to="/triggers" search={{ component: r.trigger }}>
                  {name(r.trigger!)}
                </Link>
                <span aria-hidden="true"> → </span>
                <Link to="/workflows" search={{ component: r.destination }}>
                  {name(r.destination!)}
                </Link>
              </div>
              <div>
                {source(r.trigger, "Trigger settings")}{" "}
                {source(r.destination, "Workflow logic")}{" "}
                {sources[r.key].pair && source(r.key, "Review destination")}
                <Link
                  to="/workflows"
                  search={{ component: r.destination, tab: "access" }}
                >
                  Account access
                </Link>
              </div>
            </div>
          ))}
        </>
      )}
      {!!calls?.length && (
        <>
          <h3>Agent and reply steps</h3>
          {calls.map((n) => {
            const target = n.targets.find((k) => k.startsWith("agent/"));
            return (
              <p key={n.key}>
                <b>{target ? "Call Agent · " + name(target) : "Reply"}</b> ·{" "}
                {n.approval ? "Approval required" : "No approval step"}
                {n.effect ? " · " + title(n.effect) : ""}
              </p>
            );
          })}
        </>
      )}
    </section>
  );
}
export function RetiredWorkflow({
  app,
  rights,
  requested,
}: {
  app: App;
  rights: Rights;
  requested: string;
}) {
  const target = app.sources?.replacements?.[requested];
  if (
    !rights.full_catalog ||
    !rights.read ||
    !target ||
    !app.sources?.entries[target]
  )
    return <p>Unavailable in this project.</p>;
  return (
    <section className="owner-context">
      <h2>{name(requested)} · Retired workflow</h2>
      <p>
        This workflow is unavailable in the current release. Open its original
        run for recorded steps and version evidence. Historical source may be
        unavailable.
      </p>
      <Link to="/tools" search={{ component: target }}>
        View replacement tool · {name(target)}
      </Link>
      {rights.traces && <Link to="/runs">Runs and traces</Link>}
    </section>
  );
}
