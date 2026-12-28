import { SourceHeader } from "./project/SourceHeader";
import { Button, ConsoleShell, TextField } from "@accord360/ui";
import {
  Link,
  Outlet,
  useBlocker,
  useLocation,
  useNavigate,
  useParams,
  useSearch,
} from "@tanstack/react-router";
import {
  Activity,
  ArrowRight,
  Bot,
  Cable,
  GitBranch,
  LayoutDashboard,
  LogOut,
  Radio,
  RefreshCw,
  Settings2,
  Workflow,
  Zap,
} from "lucide-react";
import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  api,
  type App,
  type Config,
  type Detail,
  type Item,
  type Rights,
  type Version,
} from "../api";
import type { ProjectEntry } from "../api/project-components";
import { sections } from "../navigation";
import { schemaIssue } from "../schemaRules";
import { stepLibrary } from "../stepLibrary";
import { graphForTrigger } from "../triggeredWorkflows";
import { Appearance } from "./Appearance";
import { friendlyName } from "./Collection";
import { Dashboard } from "./Dashboard";
import { ManagedStudio, type Discovery } from "./ManagedStudio";
import { TestRun } from "./agents/ReplyEvidence";
import { Runs } from "./runs/Runs";
import { Breadcrumbs, type Crumb } from "./shared/Breadcrumbs";
import { RegistryChoice } from "./shared/RegistryChoice";
import { controlIssue } from "./workflows/ControlEditor";
export type DraftReview = {
  id: string;
  simulation?: { kind: string; input: string; output: string };
};

type Catalog = {
  project?: ProjectEntry[];
  app: App;
  rights: Rights;
  prompts: string[];
  components: Item[];
};
const groups = [
  { title: "Agents", icon: Bot, kinds: ["agent"] },
  {
    title: "Workflows",
    icon: Workflow,
    kinds: ["workflow"],
  },
  { title: "Triggers", icon: Zap, kinds: ["trigger"] },
  { title: "Triggered Workflows", icon: Radio, kinds: ["route"] },
  { title: "Steps", icon: GitBranch, kinds: ["step", "builtin"] },
  {
    title: "Tools",
    icon: Settings2,
    kinds: ["tool"],
  },
];
export function category(key: string) {
  return groups.findIndex((g) => g.kinds.includes(key.split("/")[0]));
}
function legacySearch(i: number, key = "", q = "") {
  const params = new URLSearchParams({
    category: groups[i].title.toLowerCase(),
  });
  if (key) params.set("component", key);
  if (q) params.set("q", q);
  return "?" + params.toString();
}
export function address(i: number, key = "", q = "") {
  const params = new URLSearchParams();
  if (key) params.set("component", key);
  if (q) params.set("q", q);
  return sections[i] + (params.size ? "?" + params : "");
}
function Brand() {
  return (
    <span className="brand">
      <img className="brand-light" src="/color-horizontal.svg" alt="Agent360" />
      <img
        className="brand-dark"
        src="/dark-background-horizontal.svg"
        alt="Agent360"
      />
      <span>Studio</span>
    </span>
  );
}
function selectedTab(
  detail: Detail,
  rights: Rights,
  tab?: string,
  step?: string,
  prompt?: Detail,
) {
  if (detail.component.kind === "trigger") return "Settings";
  if (tab === "instructions" && prompt) return "Instructions";
  if (
    detail.component.kind === "workflow" &&
    (tab === "graph" || (!tab && step))
  )
    return "Graph";

  if (
    tab === "chat" &&
    detail.component.config.internal !== true &&
    rights.execute &&
    detail.component.kind === "agent"
  )
    return "Chat";
  if (tab === "playground" && detail.component.kind === "agent")
    return "Playground";
  if (tab === "tools" && detail.component.kind === "agent") return "Tools";
  if (tab === "surfaces" && detail.component.kind === "agent")
    return "Surfaces";
  if (tab === "source" && (rights.source_sync || rights.checkout))
    return "Source";
  if (tab === "test") return "Test";
  if (tab === "versions") return "Versions";
  if (tab === "access" && ["workflow", "route"].includes(detail.component.kind))
    return "Access";
  if (tab === "references") return "References";
  return "Settings";
}
function useWorkspace() {
  const go = useNavigate();
  const pathname = useLocation({ select: (l) => l.pathname });
  const query = useSearch({ from: "/_studio" });
  const { runId: initialRun } = useParams({ strict: false });
  const group = Math.max(
    0,
    sections.findIndex((x) => x === pathname.replace(/\/$/, "")),
  );
  const search = query.q ?? "";
  const browser = ["/components", "/settings", "/mcp-servers"].includes(
    pathname.replace(/\/$/, ""),
  );
  const dashboard = pathname === "/";
  const showRuns = pathname === "/runs" || pathname.startsWith("/runs/");
  const traceTab =
    query.view === "operations"
      ? "Operations"
      : query.view === "events"
        ? "Events"
        : "Waterfall";

  const [checkingSession, setCheckingSession] = useState(true);
  const [connections, setConnections] = useState<
    { key: string; name: string; project?: boolean }[]
  >([]);
  const [connection, setConnection] = useState("default");
  const [managed, setManaged] = useState<Discovery>();
  const [catalog, setCatalog] = useState<Catalog>();
  const [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const [selected, setSelected] = useState("");
  const [detail, setDetail] = useState<Detail>(),
    [settings, setSettings] = useState<Config>({});
  const [versions, setVersions] = useState<Version[]>([]),
    [settingsReview, setSettingsReview] = useState<DraftReview>(),
    [notice, setNotice] = useState("");
  const [refreshId, setRefreshId] = useState(0);
  const [traceTitle, setTraceTitle] = useState("");
  useEffect(() => setTraceTitle(""), [initialRun]);
  const sequence = useRef(0);
  const [prompt, setPrompt] = useState<Detail>();

  const [instructions, setInstructions] = useState<Config>({});
  const [instructionsReview, setInstructionsReview] = useState<DraftReview>();
  const tab =
    detail && catalog
      ? selected.startsWith("route/")
        ? query.tab === "graph"
          ? "Graph"
          : "Settings"
        : selectedTab(detail, catalog.rights, query.tab, query.step, prompt)
      : "Settings";
  const editingPrompt = tab === "Instructions" && !!prompt;
  const editor = editingPrompt
    ? prompt
    : detail?.step_schema
      ? { ...detail, component: detail.step_schema }
      : detail;
  const editorKey = editingPrompt
    ? "prompt/" + prompt.component.id
    : detail?.step_schema
      ? "step-schema/" + detail.step_schema.id
      : selected;

  const draft = editingPrompt ? instructions : settings;
  const setDraft = editingPrompt ? setInstructions : setSettings;
  const review = editingPrompt ? instructionsReview : settingsReview;
  const setReview = editingPrompt ? setInstructionsReview : setSettingsReview;
  const modified = (d: Detail | undefined, config: Config) =>
    !!d && JSON.stringify(d.component.config) !== JSON.stringify(config);
  const dirty = modified(editor, draft);
  const otherDirty = editingPrompt
    ? modified(detail, settings)
    : modified(prompt, instructions);
  const [model, setModel] = useState("");
  const [schemaKey, resetSchema] = useState(0);
  const changingModel = !!detail?.model && model !== detail.model;
  const invalidSchema =
    !!controlIssue(draft) ||
    ["input_schema", "output_schema"].some(
      (k) => !!schemaIssue(draft[k] ?? null),
    );
  const [editing, setEditing] = useState(false);
  const [sourceDirty, setSourceDirty] = useState(false);
  const unsaved = sourceDirty || dirty || otherDirty || changingModel;
  function abandon() {
    return (
      !unsaved || confirm("Discard the unsaved changes to this component?")
    );
  }
  async function run(fn: () => Promise<void>) {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await fn();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to save changes.");
    } finally {
      setBusy(false);
    }
  }
  async function load(key: string, cat: Catalog) {
    const n = ++sequence.current;
    async function read(key: string) {
      const [record, h] = await Promise.all([
        api<Detail>({ action: "detail", key }),
        /^(agent|prompt|step|trigger)\//.test(key)
          ? { versions: [] }
          : api<{ versions: Version[] }>({ action: "history", key }),
      ]);
      if (record.step_schema) {
        const history = await api<{ versions: Version[] }>({
          action: "history",
          key: "step-schema/" + record.step_schema.id,
        });
        return { record, versions: history.versions };
      }
      return { record, versions: h.versions };
    }
    const route = cat.components.find(
      (i) => i.key === key && i.kind === "route",
    );
    const promptKey = key.startsWith("agent/")
      ? key.replace(/^agent\//, "prompt/")
      : "";
    const [current, text] = await Promise.all([
      key && !key.startsWith("builtin/")
        ? read(route?.destination ?? key)
        : undefined,
      cat.prompts.includes(promptKey) ? read(promptKey) : undefined,
    ]);
    if (n !== sequence.current) return;
    const next = current?.record;
    if (next?.graph) {
      const trigger = cat.components.find((i) => i.key === route?.trigger);
      next.graph = graphForTrigger(next.graph, trigger);
    }
    setSelected(key);
    setDetail(next);
    setModel(next?.model ?? "");
    resetSchema((n) => n + 1);
    setSettings(next?.step_schema?.config ?? next?.component.config ?? {});
    setVersions(current?.versions ?? []);
    setSettingsReview(undefined);
    setPrompt(text?.record);
    setInstructions(text?.record.component.config ?? {});
    setInstructionsReview(undefined);

    if (!next) return;
    setEditing(false);
    setCatalog({ ...cat, app: { ...cat.app, generation: next.generation } });
  }
  function migrateBookmark(cat: Catalog) {
    if (!dashboard) return false;
    const url = new URL(location.href);
    const legacy = url.searchParams.get("component");
    const oldGroup = url.searchParams.get("category") ?? "";
    if(legacy && cat.rights.full_catalog && cat.app.sources?.replacements?.[legacy]){
        void go({to:"/workflows",search:{component:legacy},replace:true});
        return true;
    }
    if (
      ["reusable steps", "reusable-steps"].includes(oldGroup.toLowerCase()) ||
      (legacy?.startsWith("step/") && oldGroup !== "steps")
    ) {
      url.searchParams.set("category", "steps");
    }
    if (
      legacy?.startsWith("prompt/") ||
      legacy?.startsWith("surface/") ||
      (!legacy && ["prompts", "channels"].includes(oldGroup))
    ) {
      const owner = legacy?.replace(/^prompt\//, "agent/");
      const permitted =
        owner &&
        cat.components.some((i) => i.key === owner) &&
        cat.prompts.includes(legacy ?? "");
      url.search = legacySearch(category("agent/"), permitted ? owner : "");
      url.hash = permitted ? "instructions" : "";
    }
    if (
      oldGroup.toLowerCase() === "models" ||
      legacy?.startsWith("model/") ||
      legacy?.startsWith("provider/")
    ) {
      const owner = legacy?.startsWith("model/")
        ? legacy.replace(/^model\//, "agent/")
        : "";
      url.search = legacySearch(
        category("agent/"),
        cat.components.some((i) => i.key === owner) ? owner : "",
      );
      url.hash = "";
    }
    if (legacy?.startsWith("binding/")) {
      try {
        const [agent] = JSON.parse(legacy.slice("binding/".length));
        const key = "agent/" + agent;
        if (cat.components.some((c) => c.key === key)) {
          url.search = legacySearch(category(key), key);
          url.hash = "surfaces";
        }
      } catch {
        /* Ignore malformed legacy links. */
      }
    }
    if (
      url.searchParams.get("category") === oldGroup &&
      oldGroup === "all components"
    ) {
      const index = legacy ? category(legacy) : -1;
      url.search = index >= 0 ? address(index, legacy ?? "") : "";
      if (index < 0) url.hash = "";
    }
    const item = cat.components.find(
      (i) =>
        category(i.key) >= 0 && i.key === url.searchParams.get("component"),
    );
    const requested = groups.findIndex(
      (g) => g.title.toLowerCase() === url.searchParams.get("category"),
    );
    const i =
      requested >= 0 && (!item || groups[requested].kinds.includes(item.kind))
        ? requested
        : item
          ? category(item.key)
          : 0;
    if (url.hash === "#runs" && cat.rights.traces) {
      runView(
        url.searchParams.get("run") ?? undefined,
        url.searchParams.get("view") ?? "",
        true,
      );
      return true;
    }
    if (requested < 0 && !item) return false;
    void go({
      to: sections[i],
      search: {
        component: item?.key,
        q: url.searchParams.get("q") ?? undefined,
        tab: url.hash.slice(1) || undefined,
        step: url.searchParams.get("step") ?? undefined,
      },
      replace: true,
    });
    return true;
  }
  async function refresh() {
    const cat = await api<Catalog | Discovery>({ action: "catalog" });
    if ("projects" in cat) {
      setManaged(cat);
      return;
    }
    setCatalog(cat);
    setRefreshId((n) => n + 1);
  }
  useEffect(() => {
    if (!catalog || migrateBookmark(catalog)) return;
    const key =
      !dashboard &&
      !browser &&
      !showRuns &&
      catalog.components.find(
        (i) =>
          i.key === query.component && groups[group].kinds.includes(i.kind),
      )?.key;
    setSourceDirty(false);
    void run(() => load(key || "", catalog));
    return () => {
      sequence.current++;
    };
  }, [refreshId, pathname, query.component]);
  useBlocker({
    enableBeforeUnload: unsaved,
    shouldBlockFn: ({ current, next }) => {
      if (!unsaved) return false;
      if (
        current.pathname === next.pathname &&
        "component" in current.search &&
        "component" in next.search &&
        current.search.component === next.search.component &&
        !sourceDirty
      )
        return false;
      return !abandon();
    },
  });
  useEffect(() => {
    void api<{ key: string; name: string; project?: boolean }[]>({
      action: "connections",
    })
      .then((list) => {
        setConnections(list);
        if (list.some((c) => c.project)) {
          setConnection(list.length === 1 ? list[0].key : "");
          return;
        }
        const saved = localStorage.getItem("studio.connection");
        if (saved && list.some((c) => c.key === saved)) setConnection(saved);
      })
      .catch(() => {});
    void refresh()
      .catch(() => {})
      .finally(() => setCheckingSession(false));
  }, []);
  if (managed) return <ManagedStudio {...managed} />;
  if (!catalog && checkingSession)
    return (
      <main className="welcome">
        <p role="status">Checking Studio session…</p>
      </main>
    );
  if (!catalog)
    return (
      <main className="welcome">
        <form
          className="panel login"
          method="post"
          onSubmit={(e) => {
            e.preventDefault();
            const token = new FormData(e.currentTarget).get("token") as string;
            void run(async () => {
              await api({ action: "connect", token, key: connection });
              if (!connections[0]?.project)
                localStorage.setItem("studio.connection", connection);
              await refresh();
            });
          }}
        >
          <Brand />
          <h1>Connect to your application</h1>
          <Link className="source-link" to="/connect-project">
            <GitBranch size={15} /> Connect project
          </Link>
          {connections.length > 0 && (
            <RegistryChoice
              label={connections[0]?.project ? "Project" : "Server"}
              required
              placeholder={
                connections[0]?.project ? "Choose project" : "Choose server"
              }
              options={connections}
              value={connection}
              change={setConnection}
            />
          )}
          <p>Use the Studio token issued by your Agent360 server.</p>
          <label>
            Studio token
            <TextField
              type="password"
              key={connection}
              name="token"
              autoComplete="off"
              required
            />
          </label>
          {error && <p role="alert">{error}</p>}
          <Button type="submit" loading={busy}>
            Connect <ArrowRight size={16} />
          </Button>
        </form>
      </main>
    );
  const { app, rights, components } = catalog;
  const c = detail?.component;
  const references =
    c?.references.filter(
      (key) =>
        category(key) >= 0 && components.some((item) => item.key === key),
    ) ?? [];
  const steps = stepLibrary(components);
  const builtin = steps.find((i) => i.key === selected)?.builtin;
  const items = (i: number) =>
    groups[i].title === "Steps"
      ? steps
      : components.filter((x) => groups[i].kinds.includes(x.kind));
  function navigate(
    i: number,
    key = "",
    q = "",
    replace = false,
    chat = false,
    step?: string,
  ) {
    if (i < 0 || busy) return;
    void go({
      to: sections[i],
      search: {
        component: key || undefined,
        q: q || undefined,
        step,
        tab: chat ? "playground" : undefined,
      },
      replace,
    });
  }
  function page(runPage: boolean, id?: string) {
    if (busy) return;
    if (runPage) runView(id);
    else void go({ to: "/", search: {} });
  }
  const selectedGroup = groups[group];
  const preference =
    "agent360.view." +
    JSON.stringify([
      rights.viewer,
      app.server,
      app.workspace,
      app.application,
      selectedGroup.title,
    ]);
  const canEdit = rights.edit && !!editor?.component.schema.properties;
  const editable = canEdit && (editing || editingPrompt);
  const name =
    c?.kind === "step"
      ? (components.find((i) => i.key === selected)?.definition ??
        JSON.parse(c.id)[1])
      : friendlyName(c?.id ?? "");
  const binding = components.find(
    (i) => i.key === selected && i.kind === "route",
  );
  const displayName =
    binding?.name ??
    (typeof c?.config.name === "string" && c.config.name.trim()
      ? c.config.name
      : name);
  function visitTab(next: string) {
    void go({
      to: sections[group],
      search: {
        ...query,
        tab: next === "Settings" ? undefined : next.toLowerCase(),
        step: next === "Settings" ? undefined : query.step,
      },
    });
  }
  function runView(id?: string, view = "Waterfall", replace = false) {
    const name = view.toLowerCase();
    if (id)
      void go({
        to: "/runs/$runId",
        params: { runId: id },
        search: {
          view: name === "operations" || name === "events" ? name : undefined,
        },
        replace,
      });
    else void go({ to: "/runs", search: {}, replace });
  }
  const path: Crumb[] = [
    { label: "Dashboard", href: "/", go: () => page(false) },
  ];
  if (showRuns) {
    path.push({ label: "Runs & traces", href: "/runs", go: () => runView() });
    if (initialRun)
      path.push(
        {
          label: traceTitle || "Run " + initialRun.slice(0, 8),
          href: "/runs/" + encodeURIComponent(initialRun),
          go: () => runView(initialRun),
        },
        { label: traceTab },
      );
  } else if (browser) {
    path.push({
      label: pathname.startsWith("/mcp-") ? "MCP Servers" : "Project Settings",
    });
    if (pathname.startsWith("/components"))
      path.push({ label: "Diagnostic catalog" });
    else if (query.tab === "apps") path.push({ label: "Connected Apps" });
  } else if (!dashboard) {
    path.push({
      label: selectedGroup.title,
      href: address(group, "", search),
      go: () => navigate(group, "", search),
    });
    if (builtin) path.push({ label: builtin.name });
    if (selected && c) {
      path.push(
        {
          label: displayName,
          href: address(group, selected, search),
          go: () => visitTab(c.kind === "workflow" ? "Graph" : "Settings"),
        },
        { label: tab === "References" ? "Where used" : tab==="Surfaces"?"Channels":tab },
      );
    }
  }
  function shell(children: ReactNode) {
    return (
      <ConsoleShell
        brand={<Brand />}
        header={
          <div className="heading">
            <Breadcrumbs path={path} />
            <span className="environment" title={app.application}>
              {app.workspace.environment}
            </span>
            <SourceHeader
              key={JSON.stringify([app.server, app.workspace, app.application, rights.viewer, refreshId])}
              app={app}
              checkout={rights.checkout}
              checkoutExpires={rights.checkoutExpires}
            />
          </div>
        }
        headerActions={
          <>
            <Button
              variant="ghost"
              aria-label="Reload"
              disabled={busy}
              onClick={() => abandon() && run(refresh)}
            >
              <RefreshCw size={16} />
            </Button>
            <Appearance />
          </>
        }
        sidebarFooter={
          <>
            <div className="workspace-name" title={app.application}>
              {friendlyName(app.application)}
            </div>

            <Button
              variant="ghost"
              onClick={() => {
                if (abandon())
                  void run(async () => {
                    sequence.current++;
                    await api({ action: "disconnect" });

                    if (connections[0]?.project) {
                      window.location.replace("/");
                      return;
                    }
                    setCatalog(undefined);
                    setDetail(undefined);
                    setVersions([]);
                    setPrompt(undefined);

                    setInstructions({});
                    setInstructionsReview(undefined);
                    setSettings({});
                    setSettingsReview(undefined);
                    void go({
                      to: "/",
                      search: {},
                      replace: true,
                      ignoreBlocker: true,
                    });
                  });
              }}
            >
              <LogOut size={15} />{" "}
              {connections[0]?.project
                ? "Switch project"
                : connections.length > 1
                  ? "Switch server"
                  : "Disconnect"}
            </Button>
          </>
        }
        navigation={
          <>
            <h3>Workspace</h3>
            <a
              className="nav"
              href="/"
              aria-current={dashboard && !showRuns ? "page" : undefined}
              onClick={(e) => {
                e.preventDefault();
                page(false);
              }}
            >
              <LayoutDashboard size={17} />
              Dashboard
            </a>
            {rights.traces && (
              <a
                className="nav"
                aria-current={showRuns ? "page" : undefined}
                href="/runs"
                onClick={(e) => {
                  e.preventDefault();
                  page(true);
                }}
              >
                <Activity size={17} />
                Runs &amp; traces
              </a>
            )}
            {groups.map(
              ({ title, icon: Icon }, i) =>
                [0, 1, 5].includes(i) && (
                  <a
                    key={title}
                    href={address(i)}
                    className="nav"
                    aria-current={
                      !showRuns &&
                      !dashboard &&
                      !browser &&
                      (i === group || (i === 1 && group >= 2 && group <= 4))
                        ? "page"
                        : undefined
                    }
                    onClick={(e) => {
                      e.preventDefault();
                      navigate(i);
                    }}
                  >
                    <Icon size={17} />
                    {title}
                  </a>
                ),
            )}
            <Link to="/mcp-servers" search={{}} className="nav">
              <Cable size={17} /> MCP Servers
            </Link>
            <Link to="/settings" search={{}} className="nav">
              <Settings2 size={17} /> Project Settings
            </Link>
          </>
        }
      >
        {children}
      </ConsoleShell>
    );
  }
  return {
    shell,
    editor: {
      query,
      setInstructions,
      unsaved,
      app,
      rights,
      components,
      go,
      group,
      search,
      error,
      busy,
      selected,
      detail,
      settings,
      versions,
      notice,
      setNotice,
      tab,
      sequence,
      prompt,
      editingPrompt,
      editor,
      editorKey,
      draft,
      setDraft,
      review,
      setReview,
      dirty,
      otherDirty,
      model,
      setModel,
      schemaKey,
      resetSchema,
      changingModel,
      invalidSchema,
      editing,
      setEditing,
      setSourceDirty,
      abandon,
      run,
      refresh,
      c,
      references,
      builtin,
      items,
      navigate,
      selectedGroup,
      preference,
      canEdit,
      editable,
      name,
      binding,
      displayName,
      visitTab,
      catalog,
    },
    dashboard: { app, components, rights, refreshId, error, navigate, page },
    runs: { rights, initialRun, traceTab, runView, setTraceTitle },
  };
}
type Workspace = Exclude<ReturnType<typeof useWorkspace>, React.ReactElement>;
const Session = createContext<Workspace | null>(null);
export function useSession() {
  const value = useContext(Session);
  if (!value) throw new Error("Missing Studio session");
  return value;
}
export function Studio() {
  const state = useWorkspace();
  if (!("shell" in state)) return state;
  return (
    <Session.Provider value={state}>{state.shell(<Outlet />)}</Session.Provider>
  );
}
export function DashboardPage() {
  const { app, components, rights, refreshId, error, navigate, page } =
    useSession().dashboard;
  return (
    <>
      {error && <div role="alert">{error}</div>}
      <Dashboard
        key={refreshId}
        app={app}
        items={components}
        rights={rights}
        browse={(title) => navigate(groups.findIndex((g) => g.title === title))}
        open={(key, chat) => navigate(category(key), key, "", false, chat)}
        inspect={(id) => page(true, id)}
      />
    </>
  );
}
export function RunsPage() {
  const initialFilter = useSession().editor.search;
  const { rights, initialRun, traceTab, runView, setTraceTitle } =
    useSession().runs;
  if (!rights.traces) return <p role="alert">Trace access is required.</p>;
  if (initialRun?.startsWith("test-"))
    return <TestRun id={initialRun.slice(5)} />;
  return (
    <Runs
      rights={rights}
      initialRun={initialRun}
      initialFilter={initialFilter}
      tab={traceTab}
      visit={runView}
      describe={setTraceTitle}
    />
  );
}
