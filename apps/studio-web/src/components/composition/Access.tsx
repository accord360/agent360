import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import {
  Card,
  RegistryButton as Button,
  TextField,
  NativeSelect,
  NativeSelectOption,
} from "@accord360/ui";
import {
  Cable,
  Workflow,
  GitBranch,
  ChevronRight,
  FolderSearch,
  ShieldCheck,
} from "lucide-react";
import {
  connections,
  choose,
  preview,
  type ServiceView,
  type Assignment,
  type RouteInfo,
  type Impact,
  type Policy,
} from "../../api/composition";
import { friendlyName } from "../Collection";
import { useSession } from "../Studio";
import { DeploymentPanel } from "../project/DeploymentPanel";
import { Repository } from "../source/LocalEditor";
import "./Composition.css";
export const title = (raw: string) =>
  friendlyName(raw.split("/").at(-1) ?? raw);
export function useRead<T>(load: () => Promise<T>, key: string) {
  const [result, set] = useState<{ key: string; data?: T; failed?: boolean }>();
  const [version, retry] = useState(0);
  const scope = key + "-" + version;
  useEffect(() => {
    let active = true;
    load()
      .then((data) => {
        if (active) set({ key: scope, data });
      })
      .catch(() => {
        if (active) set({ key: scope, failed: true });
      });
    return () => {
      active = false;
    };
  }, [scope]);
  const item = scope === result?.key ? result : undefined;
  return {
    data: item?.data,
    state: item?.failed ? (
      <div role="alert">
        Unable to load this view. Your access or project may have changed.{" "}
        <Button onClick={() => retry((n) => n + 1)}>Retry</Button>
      </div>
    ) : (
      <p role="status">Loading project details…</p>
    ),
  };
}
export function ProjectSettings() {
  const { app, rights, catalog } = useSession().editor;
  return (
    <div className="workbench compose">
      <h1>Project Settings</h1>
      <p>Manage integrations and review changes to this project.</p>
      <div className="compose-grid">
        <Link to="/settings" search={{ tab: "apps" }} className="compose-tile">
          <Cable />
          <span>
            Connected Apps
            <small>Inspect application permissions and setup</small>
          </span>
          <ChevronRight />
        </Link>
        <Link to="/connect-project" className="compose-tile">
          <GitBranch />
          <span>
            Project source<small>Connect a checkout or repository</small>
          </span>
          <ChevronRight />
        </Link>
        {catalog.project && (
          <Link to="/components" search={{}} className="compose-tile">
            <FolderSearch />
            <span>
              Diagnostic catalog
              <small>Inspect source mappings and technical definitions</small>
            </span>
            <ChevronRight />
          </Link>
        )}
      </div>
      {rights.linked && (
        <section>
          <h2>Repository</h2>
          <Repository app={app} rights={rights} />
        </section>
      )}
      {rights.reviewed_deployment && (
        <DeploymentPanel
          key={JSON.stringify([app.workspace, app.application, app.generation])}
        />
      )}
    </div>
  );
}
export function Integrations({ apps = false }: { apps?: boolean }) {
  const { app, rights, go, query } = useSession().editor;
  const { data, state } = useRead(
    connections,
    JSON.stringify([
      app,
      rights,
      useSession().dashboard.refreshId,
      rights.full_catalog,
    ]),
  );
  const list =
    data?.services.filter((s) => s.kind === (apps ? "app" : "server")) ?? [];
  const shown = list.filter((s) =>
    title(s.name)
      .toLowerCase()
      .includes(query.q?.toLowerCase() ?? ""),
  );
  const page = apps ? "/settings" : "/mcp-servers";
  const selected = list.find((s) => s.key === query.component);
  const change = (q: string) =>
    void go({
      to: page,
      search: { tab: apps ? "apps" : undefined, q },
      replace: true,
    });
  const label = apps ? "Connected Apps" : "MCP Servers";
  return (
    <div className="workbench compose">
      {apps && (
        <Link to="/settings" search={{}}>
          ← Project Settings
        </Link>
      )}
      <h1>{label}</h1>
      <p>
        {apps
          ? "Inspect application access and setup. Personal accounts stay private."
          : "Review available operations, dependencies and where servers are used."}
      </p>
      {!data ? (
        state
      ) : query.component ? (
        <>
          <Link
            to={page}
            search={{ tab: apps ? "apps" : undefined, q: query.q }}
          >
            ← All {label}
          </Link>
          {!selected ? (
            <p role="alert">This integration is unavailable in this project.</p>
          ) : (
            <Card className="compose-card">
              <h2>{apps?"Connected App":"MCP Server"} · {title(selected.name)}</h2>
              {selected.operations ? (
                <>
                  <h3>Operations</h3>
                  <p>{selected.operations.map(title).join(" · ")}</p>
                  <h3>Authentication</h3>
                  <p>
                    Personal access ·{" "}
                    {selected.personalSetup
                      ? "Verified for each requester"
                      : "No setup"}
                  </p>
                  <p>
                    System access ·{" "}
                    {selected.provisioned
                      ? "Provisioned, checked per use"
                      : selected.systemSetup
                        ? "Awaiting connection"
                        : "No setup"}
                  </p>
                  {!apps && (
                    <>
                      <h3>Required apps</h3>
                      <p>
                        Server sign-in covers only the server. Each app needs
                        its own permission.
                      </p>
                      {selected.apps?.map((a) => (
                        <p key={a.name + a.operation}>
                          <Link
                            to="/settings"
                            search={{
                              tab: "apps",
                              component: "connected-app/" + a.name,
                            }}
                          >
                            {title(a.name)}
                          </Link>{" "}
                          ·{" "}
                          {a.operation === "*"
                            ? "All operations"
                            : title(a.operation)}{" "}
                          · {a.scopes.join(", ")}
                        </p>
                      ))}
                    </>
                  )}
                </>
              ) : (
                <p>Setup details require project access.</p>
              )}
              <h3>Where used</h3>
              <RouteList data={data} service={selected.key} />
            </Card>
          )}
        </>
      ) : (
        <>
          <TextField
            type="search"
            aria-label={"Search " + label}
            placeholder={"Search " + label}
            value={query.q ?? ""}
            onChange={(e) => change(e.target.value)}
          />
          <div className="compose-grid">
            {shown.map((s) => (
              <Link
                key={s.key}
                to={page}
                search={{
                  tab: apps ? "apps" : undefined,
                  component: s.key,
                  q: query.q,
                }}
                className="compose-tile"
              >
                <Cable />
                <span>
                  {title(s.name)}
                  <small>
                    {s.operations?.map(title).join(" · ") ||
                      "View authorized details"}
                  </small>
                </span>
                <ChevronRight />
              </Link>
            ))}
          </div>
          {!shown.length && (
            <Card className="compose-card">
              <h2>
                {list.length
                  ? "No matching integrations"
                  : "No " + label + " available"}
              </h2>
              <p>
                {list.length
                  ? "Try another search."
                  : "Select an integration in the project and rebuild to make it available here. Registering it grants no access."}
              </p>
            </Card>
          )}
        </>
      )}
    </div>
  );
}
function RouteList({ data, service }: { data: ServiceView; service: string }) {
  const matches = data.routes.filter((r) =>
    r.access?.some((a) => a.service === service),
  );
  return matches.length ? (
    matches.map((r) => (
      <Link
        key={r.trigger + r.target}
        to="/workflows"
        search={{ component: "workflow/" + r.workflow, tab: "access" }}
        className="compose-tile"
      >
        <Workflow />
        {title(r.workflow)} · {title(r.trigger)}
        <ChevronRight />
      </Link>
    ))
  ) : (
    <p>No visible uses in triggered workflows.</p>
  );
}
function reason(n: Assignment) {
  return n.path.map((k) => title(k)).join(" → ");
}
function Account({
  item,
  route,
  canEdit,
}: {
  item: Assignment;
  route: RouteInfo;
  canEdit: boolean;
}) {
  const [impact, set] = useState<Impact>();
  const [choice, update] = useState("");
  const [draft, edit] = useState<Policy>();
  const [failure, fail] = useState(false);
  const [busy, work] = useState(false);
  const user = route.mode === "user";
  async function check() {
    work(true);
    fail(false);
    set(undefined);
    try {
      const proposal = choose(route, item, choice);
      const result = await preview(route, proposal);
      if (result.revision !== route.revision) throw Error();
      edit(proposal);
      set(result);
    } catch {
      fail(true);
    } finally {
      work(false);
    }
  }
  return (
    <div className="compose-need">
      <strong>
        {title(item.service)} · {title(item.operation)}
      </strong>
      <p>
        {reason(item)} {item.conditional ? " · When needed" : ""}
      </p>
      <p>
        Required for {item.reasons.map(title).join(" → ")} ·{" "}
        {item.required.join(", ")} · {title(item.resource)}
      </p>
      <p>
        {item.source === "personal"
          ? "Personal · initiating user"
          : title(item.source)}{" "}
        {item.slot && "· " + title(item.slot)} · {item.status}
        {item.status === "assignment unavailable"
          ? " · Contact the project owner to repair this assignment."
          : item.source === "personal"
            ? " · If needed, connect privately in the original conversation."
            : ""}
      </p>
      {canEdit &&
        route.policy &&
        (!user || item.eligible.length > 0 || item.source === "shared") && (
          <details>
            <summary>
              {user ? "Review shared access" : "Configure this use"}
            </summary>
            <label>
              {user
                ? "Approved connection for this operation"
                : "System connection"}
              <NativeSelect
                value={choice}
                disabled={busy}
                onChange={(e) => {
                  update(e.target.value);
                  set(undefined);
                  fail(false);
                }}
              >
                <NativeSelectOption value="">
                  Choose a proposal
                </NativeSelectOption>
                {user ? (
                  <NativeSelectOption value="personal">
                    Keep personal access
                  </NativeSelectOption>
                ) : (
                  <>
                    <NativeSelectOption value="parent">
                      Inherit parent
                    </NativeSelectOption>
                    <NativeSelectOption value="root">
                      Use trigger account
                    </NativeSelectOption>
                  </>
                )}
                {!user &&
                  item.eligible.map((s) => (
                    <NativeSelectOption key={"root/" + s} value={"root/" + s}>
                      Set trigger default · {title(s)}
                    </NativeSelectOption>
                  ))}
                {item.eligible.map((s) => (
                  <NativeSelectOption key={s} value={s}>
                    {title(s)}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </label>
            <Button onClick={check} disabled={!choice || busy}>
              Preview access change
            </Button>
            {failure && (
              <p role="alert">
                That selection is unavailable. Refresh to check current access.
              </p>
            )}
            {impact && (
              <div role="status">
                <p>Review only · Running access is unchanged.</p>
                {!impact.changes.length && (
                  <p>No change to effective access.</p>
                )}
                {impact.changes.map((c) => (
                  <p key={c.to.key}>
                    {reason(c.to)} · {c.from.slot ?? "Personal"} →{" "}
                    {c.to.slot ?? "Personal"}
                  </p>
                ))}
                <p>
                  Review the policy in the project source before deploying.
                  Draft execution is unavailable for this change.
                </p>
                <details>
                  <summary>Proposed policy</summary>
                  <pre>{JSON.stringify(draft, null, 2)}</pre>
                </details>
              </div>
            )}
          </details>
        )}
    </div>
  );
}
export function AccessPanel({
  workflow,
  trigger,
}: {
  workflow: string;
  trigger?: string;
}) {
  const { app, rights } = useSession().editor;
  const { data, state } = useRead(
    connections,
    JSON.stringify([
      app,
      rights,
      useSession().dashboard.refreshId,
      workflow,
      trigger,
    ]),
  );
  const routes = data?.routes.filter(
    (r) => r.workflow === workflow && (!trigger || trigger === r.trigger),
  );
  return (
    <section className="compose">
      <h2>
        <ShieldCheck size={18} /> Execution access
      </h2>
      {!data ? (
        state
      ) : !routes?.length ? (
        <p>No visible trigger bindings for this workflow.</p>
      ) : (
        routes.map((r) => (
          <Card
            key={r.trigger + JSON.stringify([r.target, r.revision])}
            className="compose-card"
          >
            <h3>
              {title(r.trigger)} {r.target && "· " + title(r.target)}
            </h3>
            <p>
              {r.mode === "user" || r.mode === "verified user"
                ? "Uses the initiating user throughout. Approved shared operations remain restricted by that user’s permissions."
                : r.mode === "system"
                  ? "Uses only the designated system identity."
                  : "No service policy is visible for this binding."}
            </p>
            {r.access?.map((n) => (
              <Account key={n.key} item={n} route={r} canEdit={data.assign} />
            ))}
          </Card>
        ))
      )}
    </section>
  );
}
