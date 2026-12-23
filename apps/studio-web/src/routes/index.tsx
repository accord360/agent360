import { ControlEditor, controlIssue, type Settings } from "../ControlEditor";
import { RegistryChoice } from "../RegistryChoice";
import { ManagedStudio, type Discovery } from "../ManagedStudio";
import { graphForTrigger } from "../triggeredWorkflows";
import { SchemaField } from "../SchemaField";
import { schemaIssue } from "../schemaRules";
import { RegisteredSettings } from "../RegisteredSettings";
import { RegistryButton, Textarea, Checkbox } from "@accord360/ui";
import { TriggerSettings } from "../Triggers";
import { BuiltinDetail } from "../BuiltinSteps";
import { stepLibrary } from "../stepLibrary";
import { AgentModel } from "../AgentSettings";
import { ComponentTest } from "../ComponentTest";
import { AgentVersions } from "../AgentVersions";
import { Instructions } from "../Instructions";
import { Breadcrumbs, type Crumb } from "../Breadcrumbs";
import { AgentSurfaces } from "../AgentSurfaces";
import { Dashboard } from "../Dashboard";
import { Appearance } from "../Appearance";
import { AgentChat } from "../AgentChat";
import { Collection, label, KindIcon } from "../Collection";
import { Source } from "../Source";
import { Sync } from "../Sync";
import { Runs } from "../Runs";
import { LayoutDashboard, Activity } from "lucide-react";
import { createFileRoute } from "@tanstack/react-router";
import { WorkflowView, StepUsage } from "../WorkflowView";
import { useEffect, useState, useRef } from "react";
import { ConsoleShell, Button, TextField } from "@accord360/ui";
import {
  MessageSquare,
  Network,
  Server,
  SlidersHorizontal,
  Bot,
  Workflow,
  GitBranch,
  FileText,
  Radio,
  Zap,
  Settings2,
  History,
  LogOut,
  ChevronRight,
  ArrowLeft,
  ArrowRight,
  GitCompare,
  RefreshCw,
} from "lucide-react";
import {
  api,
  type Item,
  type App,
  type Detail,
  type Version,
  type Config,
  type Rights,
} from "../api";
export const Route = createFileRoute("/")({ component: Studio });
type DraftReview = {
  id: string;
  simulation?: { kind: string; input: string; output: string };
};

type Catalog = {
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
function category(key: string) {
  return groups.findIndex((g) => g.kinds.includes(key.split("/")[0]));
}
function address(i: number, key = "", q = "") {
  const params = new URLSearchParams({
    category: groups[i].title.toLowerCase(),
  });
  if (key) params.set("component", key);
  if (q) params.set("q", q);
  return "?" + params.toString();
}
function display(value: unknown) {
  return typeof value === "string" ? value : JSON.stringify(value, null, 2);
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
function selectedTab(detail: Detail, rights: Rights, prompt?: Detail) {
  if (detail.component.kind === "trigger") return "Settings";
  if (location.hash === "#instructions" && prompt) return "Instructions";
  if (
    detail.component.kind === "workflow" &&
    (location.hash === "#graph" ||
      (!location.hash && new URL(location.href).searchParams.has("step")))
  )
    return "Graph";
  const hash = location.hash;
  if (
    hash === "#chat" &&
    detail.component.config.internal !== true &&
    rights.execute &&
    detail.component.kind === "agent"
  )
    return "Chat";
  if (hash === "#surfaces" && detail.component.kind === "agent")
    return "Surfaces";
  if (hash === "#source" && rights.source_sync) return "Source";
  if (hash === "#test") return "Test";
  if (hash === "#versions") return "Versions";
  if (hash === "#references") return "References";
  return "Settings";
}
function Studio() {
  const [checkingSession, setCheckingSession] = useState(true);
  const [connections, setConnections] = useState<
    { key: string; name: string }[]
  >([]);
  const [connection, setConnection] = useState("default");
  const [managed, setManaged] = useState<Discovery>();
  const [catalog, setCatalog] = useState<Catalog>();
  const [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const [selected, setSelected] = useState(""),
    [group, setGroup] = useState(1),
    [search, setSearch] = useState("");
  const [detail, setDetail] = useState<Detail>(),
    [settings, setSettings] = useState<Config>({});
  const [versions, setVersions] = useState<Version[]>([]),
    [settingsReview, setSettingsReview] = useState<DraftReview>(),
    [notice, setNotice] = useState("");
  const [refreshId, setRefreshId] = useState(0);
  const [dashboard, setDashboard] = useState(true);
  const [traceTitle, setTraceTitle] = useState("");
  const [traceTab, setTraceTab] = useState("Waterfall");
  const [initialRun, setInitialRun] = useState<string>();
  const [showRuns, setShowRuns] = useState(false);
  const [tab, setTab] = useState("Settings");
  const sequence = useRef(0);
  const [prompt, setPrompt] = useState<Detail>();

  const [instructions, setInstructions] = useState<Config>({});
  const [instructionsReview, setInstructionsReview] = useState<DraftReview>();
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
    setTab(
      route
        ? location.hash === "#graph"
          ? "Graph"
          : "Settings"
        : selectedTab(next, cat.rights, text?.record),
    );
    setCatalog({ ...cat, app: { ...cat.app, generation: next.generation } });
  }
  async function restore(cat: Catalog) {
    const url = new URL(location.href);
    const legacy = url.searchParams.get("component");
    const oldGroup = url.searchParams.get("category") ?? "";
    if (
      ["reusable steps", "reusable-steps"].includes(oldGroup.toLowerCase()) ||
      (legacy?.startsWith("step/") && oldGroup !== "steps")
    ) {
      url.searchParams.set("category", "steps");
      window.history.replaceState(null, "", url);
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
      url.search = address(category("agent/"), permitted ? owner : "");
      url.hash = permitted ? "instructions" : "";
      window.history.replaceState(null, "", url);
    }
    if (
      oldGroup.toLowerCase() === "models" ||
      legacy?.startsWith("model/") ||
      legacy?.startsWith("provider/")
    ) {
      const owner = legacy?.startsWith("model/")
        ? legacy.replace(/^model\//, "agent/")
        : "";
      url.search = address(
        category("agent/"),
        cat.components.some((i) => i.key === owner) ? owner : "",
      );
      url.hash = "";
      window.history.replaceState(null, "", url);
    }
    if (legacy?.startsWith("binding/")) {
      try {
        const [agent] = JSON.parse(legacy.slice("binding/".length));
        const key = "agent/" + agent;
        if (cat.components.some((c) => c.key === key)) {
          url.search = address(category(key), key);
          url.hash = "surfaces";
          window.history.replaceState(null, "", url);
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
      window.history.replaceState(null, "", url);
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
    setDashboard(requested < 0 && !item);
    const runId = cat.rights.traces
      ? (url.searchParams.get("run") ?? undefined)
      : undefined;
    if (runId !== initialRun) setTraceTitle("");
    setInitialRun(runId);
    setTraceTab(
      ["Operations", "Events"].find(
        (t) => t.toLowerCase() === url.searchParams.get("view"),
      ) ?? "Waterfall",
    );
    setGroup(i);
    setShowRuns(
      url.hash === "#runs" && (cat.rights.traces || cat.rights.execute),
    );
    setSearch(url.searchParams.get("q") ?? "");
    await load(item?.key ?? "", cat);
  }
  async function refresh() {
    const cat = await api<Catalog | Discovery>({ action: "catalog" });
    if ("projects" in cat) {
      setManaged(cat);
      return;
    }
    setCatalog(cat);
    setRefreshId((n) => n + 1);
    await restore(cat);
  }
  useEffect(() => {
    if (!catalog) return;
    // popstate fires after the browser has already changed the URL.
    const displayedUrl = location.href;
    const back = () => {
      if (
        detail &&
        selected &&
        new URL(location.href).searchParams.get("component") === selected &&
        location.hash !== "#runs"
      ) {
        setTab(
          selected.startsWith("route/")
            ? location.hash === "#graph"
              ? "Graph"
              : "Settings"
            : selectedTab(detail, catalog.rights, prompt),
        );
        return;
      }
      if (!abandon()) {
        window.history.pushState(null, "", displayedUrl);
        return;
      }
      void run(() => restore(catalog));
    };
    window.addEventListener("popstate", back);
    return () => window.removeEventListener("popstate", back);
  });
  useEffect(() => {
    void api<{ key: string; name: string }[]>({ action: "connections" })
      .then((list) => {
        setConnections(list);
        const saved = localStorage.getItem("studio.connection");
        if (saved && list.some((c) => c.key === saved)) setConnection(saved);
      })
      .catch(() => {});
    void refresh()
      .catch(() => {})
      .finally(() => setCheckingSession(false));
  }, []);
  useEffect(() => {
    if (!unsaved) return;
    const guard = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", guard);
    return () => window.removeEventListener("beforeunload", guard);
  }, [unsaved]);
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
              localStorage.setItem("studio.connection", connection);
              await refresh();
            });
          }}
        >
          <Brand />
          <h1>Connect to your application</h1>
          {connections.length > 0 && (
            <RegistryChoice
              label="Server"
              required
              placeholder="Choose server"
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
    if (i < 0 || busy || !abandon()) return;
    setDashboard(false);
    const href =
      address(i, key, q) +
      (step ? "&step=" + encodeURIComponent(step) : "") +
      (chat ? "#chat" : "");
    if (replace) window.history.replaceState(null, "", href);
    else window.history.pushState(null, "", href);
    setGroup(i);
    setShowRuns(false);
    setSearch(q);
    void run(() => load(key, catalog!));
  }
  function page(runPage: boolean, id?: string) {
    if (busy || !abandon()) return;
    const url = new URL(location.pathname, location.origin);
    if (id) url.searchParams.set("run", id);
    if (runPage) url.hash = "runs";
    window.history.pushState(null, "", url);
    void run(() => restore(catalog!));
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
      : label(c?.id ?? "");
  const binding = components.find(
    (i) => i.key === selected && i.kind === "route",
  );
  const displayName =
    binding?.name ??
    (typeof c?.config.name === "string" && c.config.name.trim()
      ? c.config.name
      : name);
  function visitTab(next: string) {
    if (next !== tab && sourceDirty && !abandon()) return;
    const url = new URL(location.href);
    if (next === "Settings") url.searchParams.delete("step");
    url.hash = next === "Settings" ? "" : next.toLowerCase();
    if (url.href !== location.href) window.history.pushState(null, "", url);
    setTab(next);
  }
  function runView(id?: string, view = "Waterfall") {
    const url = new URL(location.pathname, location.origin);
    if (id) url.searchParams.set("run", id);
    if (id && view !== "Waterfall")
      url.searchParams.set("view", view.toLowerCase());
    url.hash = "runs";
    if (url.href !== location.href) window.history.pushState(null, "", url);
    if (id !== initialRun) setTraceTitle("");
    setInitialRun(id);
    setTraceTab(view);
  }
  const path: Crumb[] = [
    { label: "Dashboard", href: "/", go: () => page(false) },
  ];
  if (showRuns) {
    path.push({ label: "Runs & traces", href: "/#runs", go: () => runView() });
    if (initialRun)
      path.push(
        {
          label: traceTitle || "Run " + initialRun.slice(0, 8),
          href: "?run=" + encodeURIComponent(initialRun) + "#runs",
          go: () => runView(initialRun),
        },
        { label: traceTab },
      );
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
        { label: tab },
      );
    }
  }
  return (
    <ConsoleShell
      brand={<Brand />}
      header={
        <div className="heading">
          <Breadcrumbs path={path} />
          <span className="environment" title={app.application}>
            {app.workspace.environment}
          </span>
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
            {app.application}
          </div>
          <small className="workspace-id">
            <Server size={14} />
            {app.server} · {app.workspace.tenant} / {app.workspace.project} /{" "}
            {app.workspace.environment}
          </small>
          <Button
            variant="ghost"
            onClick={() => {
              if (abandon())
                void run(async () => {
                  sequence.current++;
                  await api({ action: "disconnect" });
                  setShowRuns(false);
                  setCatalog(undefined);
                  setDetail(undefined);
                  setVersions([]);
                  setPrompt(undefined);

                  setInstructions({});
                  setInstructionsReview(undefined);
                  setSettings({});
                  setSettingsReview(undefined);
                  window.history.replaceState(null, "", location.pathname);
                });
            }}
          >
            <LogOut size={15} />{" "}
            {connections.length > 1 ? "Switch server" : "Disconnect"}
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
          {(rights.traces || rights.execute) && (
            <a
              className="nav"
              aria-current={showRuns ? "page" : undefined}
              href="#runs"
              onClick={(e) => {
                e.preventDefault();
                page(true);
              }}
            >
              <Activity size={17} />
              Runs &amp; traces
            </a>
          )}
          <h3>Components</h3>
          {groups.map(({ title, icon: Icon }, i) => (
            <a
              key={title}
              href={address(i)}
              className="nav"
              aria-current={
                !showRuns && !dashboard && i === group ? "page" : undefined
              }
              onClick={(e) => {
                e.preventDefault();
                navigate(i);
              }}
            >
              <Icon size={17} />
              {title}
              <small>{items(i).length}</small>
            </a>
          ))}
        </>
      }
    >
      {showRuns ? (
        <Runs
          items={components}
          rights={rights}
          initialRun={initialRun}
          tab={traceTab}
          visit={runView}
          describe={setTraceTitle}
        />
      ) : dashboard ? (
        <>
          {error && <div role="alert">{error}</div>}
          <Dashboard
            key={refreshId}
            app={app}
            items={components}
            rights={rights}
            browse={(title) =>
              navigate(groups.findIndex((g) => g.title === title))
            }
            open={(key, chat) => navigate(category(key), key, "", false, chat)}
            inspect={(id) => page(true, id)}
          />
        </>
      ) : (
        <div
          className={
            selected && tab === "Chat" ? "workbench chatting" : "workbench"
          }
        >
          <div className="section-title">
            {selected ? (
              <Button
                variant="ghost"
                onClick={() => navigate(group, "", search, true)}
              >
                <ArrowLeft size={16} />
                Back to {selectedGroup.title}
              </Button>
            ) : (
              <h1>
                {selectedGroup.title}
                <span aria-hidden="true" className="collection-count">
                  {items(group).length}
                </span>
              </h1>
            )}
            <small>Generation {app.generation}</small>
          </div>
          {error && <div role="alert">{error}</div>}
          {notice && <p role="status">{notice}</p>}
          <div>
            {!selected ? (
              <Collection
                catalog={components}
                allowed={rights.edit}
                key={preference}
                preference={preference}
                title={selectedGroup.title}
                icon={selectedGroup.icon}
                items={items(group)}
                search={search}
                onSearch={(q) => {
                  setSearch(q);
                  window.history.replaceState(null, "", address(group, "", q));
                }}
                href={(key) =>
                  address(
                    category(key),
                    key,
                    category(key) === group ? search : "",
                  )
                }
                select={(key) =>
                  navigate(
                    category(key),
                    key,
                    category(key) === group ? search : "",
                  )
                }
              />
            ) : builtin ? (
              <BuiltinDetail
                key={selected}
                definition={builtin}
                catalog={components}
                select={(key) => navigate(category(key), key, search)}
              />
            ) : c && detail ? (
              <section className="panel editor">
                <header className="component-header">
                  <KindIcon kind={binding ? "route" : c.kind} />
                  <div>
                    <h2>{displayName}</h2>
                    {c.kind === "agent" && (
                      <small>
                        {c.config.internal ? "Internal" : "Surface-enabled"}{" "}
                        ·{" "}
                      </small>
                    )}
                    <small>
                      {binding?.caption ??
                        (displayName === name ? c.kind : name) +
                          " · " +
                          app.release}
                    </small>
                  </div>
                  {binding?.destination && (
                    <Button
                      variant="secondary"
                      onClick={() =>
                        navigate(
                          category(binding.destination!),
                          binding.destination!,
                        )
                      }
                    >
                      Open workflow
                    </Button>
                  )}
                  {!binding && (
                    <span className="environment">
                      {c.kind === "trigger"
                        ? "Registered"
                        : unsaved
                          ? "Modified"
                          : canEdit
                            ? "Active"
                            : "Read only"}
                    </span>
                  )}
                </header>
                <div className="tabs">
                  {(binding
                    ? ["Settings", "Graph"]
                    : c.kind === "trigger"
                      ? ["Settings"]
                      : [
                          "Settings",
                          ...(c.kind === "workflow" ? ["Graph"] : []),
                          "Test",
                          ...(c.kind === "agent" &&
                          c.config.internal !== true &&
                          rights.execute
                            ? ["Chat"]
                            : []),
                          ...(prompt ? ["Instructions"] : []),
                          ...(c.kind === "agent" ? ["Surfaces"] : []),
                          "Versions",
                          "References",
                          ...(rights.source_sync ? ["Source"] : []),
                        ]
                  ).map((t) => (
                    <RegistryButton
                      variant="ghost"
                      aria-pressed={tab === t}
                      key={t}
                      onClick={() => {
                        visitTab(t);
                      }}
                    >
                      {t === "Instructions" && <FileText size={14} />}
                      {t === "Graph" && <Workflow size={14} />}
                      {t === "Versions" && <History size={14} />}
                      {t === "Settings" && <SlidersHorizontal size={14} />}
                      {t === "Chat" && <MessageSquare size={14} />}
                      {t === "Surfaces" && <Radio size={14} />}
                      {t === "References" && <Network size={14} />}
                      {t}
                    </RegistryButton>
                  ))}
                </div>
                {c.kind === "agent" &&
                  c.config.internal !== true &&
                  rights.execute && (
                    <AgentChat
                      key={selected}
                      agent={c.id}
                      model={detail.model}
                      displayName={displayName}
                      visible={tab === "Chat"}
                    />
                  )}
                {c.kind === "agent" && tab === "Surfaces" && (
                  <AgentSurfaces
                    key={selected + ":" + detail.generation}
                    detail={detail}
                    rights={rights}
                    blocked={unsaved || busy}
                    environment={app.workspace.environment}
                    published={async () => {
                      await refresh();
                      setNotice("Surface published.");
                    }}
                  />
                )}
                {tab === "Graph" && (
                  <WorkflowView
                    key={selected}
                    graph={detail.graph}
                    rights={rights}
                    refresh={refresh}
                    open={(k) => navigate(category(k), k)}
                  />
                )}
                {tab === "Test" && (
                  <ComponentTest
                    key={selected + detail.generation}
                    detail={detail}
                    rights={rights}
                  />
                )}
                {tab === "Settings" && c.kind === "step" && (
                  <>
                    <StepUsage
                      id={c.id}
                      items={components}
                      open={(k, step) =>
                        navigate(
                          category(k),
                          k,
                          k.startsWith("step/") ? search : "",
                          false,
                          false,
                          step,
                        )
                      }
                    />
                  </>
                )}
                {c.kind === "trigger" && (
                  <TriggerSettings
                    key={selected}
                    items={components}
                    detail={detail}
                    preference={preference}
                    allowed={rights.edit}
                    open={(k) => navigate(category(k), k)}
                  />
                )}
                {tab === "Settings" &&
                  (binding || c.kind === "workflow" || c.kind === "tool") && (
                    <RegisteredSettings
                      output={detail.tool_output_schema}
                      key={selected}
                      component={c}
                      binding={binding}
                      items={components}
                      allowed={rights.edit}
                      storage={"studio.proposal." + preference + "." + selected}
                      open={(k) => navigate(category(k), k)}
                    />
                  )}
                {!(binding || c.kind === "workflow" || c.kind === "tool") &&
                  c.kind !== "trigger" &&
                  (tab === "Settings" || editingPrompt) &&
                  editor && (
                    <>
                      {!editingPrompt && c.kind === "agent" && detail.model && (
                        <AgentModel
                          key={selected + ":" + detail.generation}
                          model={model}
                          select={setModel}
                          detail={detail}
                          rights={rights}
                          blocked={!editing || dirty || otherDirty || busy}
                          published={async () => {
                            await refresh();
                            setNotice("Model published.");
                          }}
                        />
                      )}
                      {c.kind === "step" &&
                        !draft.control &&
                        (detail.step_schema ? (
                          <section>
                            <h3>Step schemas · v{String(c.config.version)}</h3>
                            <p>
                              Changes apply to every registration listed above
                              for this version. Leave a schema blank to keep the
                              registered contract alone. Tests use published
                              schemas.
                            </p>
                          </section>
                        ) : (
                          <p>
                            Schema access requires permission for every workflow
                            and step sharing this version.
                          </p>
                        ))}
                      {!editingPrompt && canEdit && !editing && (
                        <Button
                          variant="secondary"
                          onClick={() => setEditing(true)}
                        >
                          Edit settings
                        </Button>
                      )}
                      {Object.entries(draft)
                        .sort(
                          ([a], [b]) =>
                            Number(a.endsWith("_schema")) -
                            Number(b.endsWith("_schema")),
                        )
                        .map(([k, v]) => {
                          const field = editor.component.schema.properties?.[k];
                          function change(value: unknown) {
                            setDraft({ ...draft, [k]: value });
                            setReview(undefined);
                            setNotice("");
                          }
                          if (c.kind === "step" && draft.control)
                            return k === "control" ? (
                              <ControlEditor
                                key={k}
                                settings={draft as unknown as Settings}
                                disabled={!editable || busy}
                                change={change}
                              />
                            ) : null;
                          if (k === "internal" && c.kind === "agent")
                            return (
                              <div className="agent-exposure" key={k}>
                                <label>
                                  <Checkbox
                                    checked={!!v}
                                    disabled={
                                      !field ||
                                      !editable ||
                                      busy ||
                                      changingModel
                                    }
                                    onCheckedChange={(v) => change(v === true)}
                                  />
                                  Internal
                                </label>
                                <small>
                                  {v
                                    ? "Surface messages are blocked. Authorized workflow calls remain available."
                                    : "Authorized surfaces and workflow calls are allowed."}
                                </small>
                              </div>
                            );
                          if (field?.type === "json-schema")
                            return (
                              <SchemaField
                                key={k + schemaKey}
                                step={c.kind === "step"}
                                name={k}
                                value={v}
                                change={change}
                                disabled={!editable || busy || changingModel}
                              />
                            );
                          if (editingPrompt && k === "text")
                            return (
                              <Instructions
                                key={editorKey}
                                value={String(v)}
                                editable={editable && !!field}
                                busy={busy}
                                change={change}
                              />
                            );
                          return (
                            <label key={k}>
                              {k === "name"
                                ? "Display name"
                                : k === "max_model_calls"
                                  ? "Max model calls"
                                  : k.replaceAll("_", " ")}
                              {!editable || !field ? (
                                <pre>{display(v)}</pre>
                              ) : k === "name" && field.type === "string" ? (
                                <TextField
                                  value={String(v)}
                                  disabled={busy || changingModel}
                                  maxLength={128}
                                  onChange={(e) => change(e.target.value)}
                                />
                              ) : field.type === "string" ? (
                                <Textarea
                                  rows={11}
                                  disabled={busy}
                                  value={String(v)}
                                  onChange={(e) => change(e.target.value)}
                                />
                              ) : field.type === "integer" ? (
                                <TextField
                                  disabled={busy || changingModel}
                                  type="number"
                                  min={1}
                                  max={field.maximum}
                                  value={Number(v)}
                                  onChange={(e) =>
                                    change(Number(e.target.value))
                                  }
                                />
                              ) : (
                                <Checkbox
                                  disabled={busy}
                                  checked={Boolean(v)}
                                  onCheckedChange={(v) => change(v === true)}
                                />
                              )}
                            </label>
                          );
                        })}
                      {!Object.keys(draft).length && (
                        <p>
                          Registered by the application. See References for
                          connected components.
                        </p>
                      )}
                      {rights.source_sync && (!dirty || review) && editable && (
                        <Sync
                          key={
                            editorKey + editor.generation + (review?.id ?? "")
                          }
                          component={editorKey}
                          generation={editor.generation}
                          id={review?.id}
                        />
                      )}
                      {rights.source_sync &&
                        c.kind === "agent" &&
                        detail.model && (
                          <Sync
                            key={"model/" + c.id + detail.generation}
                            component={"model/" + c.id}
                            generation={detail.generation}
                          />
                        )}
                      {rights.source_sync &&
                        c.kind === "agent" &&
                        c.references
                          .filter((k) => k.startsWith("agent-tool/"))
                          .map((k) => (
                            <Sync
                              key={k + detail.generation}
                              component={k}
                              generation={detail.generation}
                            />
                          ))}
                      {review && (
                        <section>
                          <h3>Review changes · {app.workspace.environment}</h3>
                          {Object.keys(draft)
                            .filter(
                              (k) =>
                                JSON.stringify(draft[k]) !==
                                JSON.stringify(editor.component.config[k]),
                            )
                            .map((k) => (
                              <div className="diff" key={k}>
                                <div>
                                  <small>Active</small>
                                  <pre>
                                    {display(editor.component.config[k])}
                                  </pre>
                                </div>
                                <div>
                                  <small>Draft</small>
                                  <pre>{display(draft[k])}</pre>
                                </div>
                              </div>
                            ))}
                          {review.simulation && (
                            <section aria-label="Isolated preview">
                              <h4>Isolated preview</h4>
                              {review.simulation.kind ===
                                "offline-request-echo" && (
                                <p>
                                  This offline fixture echoes the request. No
                                  live model was called.
                                </p>
                              )}
                              <small>Fixture input</small>
                              <pre>{review.simulation.input}</pre>
                              <small>Fixture output</small>
                              <pre>{review.simulation.output}</pre>
                            </section>
                          )}
                        </section>
                      )}
                      {canEdit && !changingModel && (
                        <footer>
                          <Button
                            disabled={(!dirty && !editing) || busy}
                            variant="secondary"
                            onClick={() => {
                              setEditing(false);
                              setDraft(editor.component.config);
                              resetSchema((n) => n + 1);
                              setReview(undefined);
                            }}
                          >
                            Reset
                          </Button>
                          {otherDirty && (
                            <small>
                              Finish or reset changes in the other tab before
                              publishing.
                            </small>
                          )}
                          {!review ? (
                            <Button
                              loading={busy}
                              disabled={
                                !dirty || changingModel || invalidSchema
                              }
                              onClick={() =>
                                run(async () => {
                                  const request = sequence.current;
                                  const result = await api<{ id: string }>({
                                    action: "save",
                                    key: editorKey,
                                    base: editor.generation,
                                    config: draft,
                                  });
                                  await api({
                                    action: "validate",
                                    id: result.id,
                                  });
                                  const preview = rights.preview
                                    ? await api<
                                        Pick<DraftReview, "simulation">
                                      >({
                                        action: "preview",
                                        id: result.id,
                                      })
                                    : undefined;
                                  if (request === sequence.current)
                                    setReview({
                                      id: result.id,
                                      simulation: preview?.simulation,
                                    });
                                })
                              }
                            >
                              <GitCompare size={16} />
                              Review and save
                            </Button>
                          ) : (
                            <Button
                              loading={busy}
                              disabled={
                                !rights.publish || otherDirty || changingModel
                              }
                              onClick={() =>
                                run(async () => {
                                  await api({
                                    action: "publish",
                                    id: review.id,
                                  });
                                  await refresh();
                                  setNotice(
                                    "Published to " + app.workspace.environment,
                                  );
                                })
                              }
                            >
                              Publish to {app.workspace.environment}
                            </Button>
                          )}
                        </footer>
                      )}
                    </>
                  )}
                {tab === "Versions" && c.kind === "agent" && (
                  <AgentVersions
                    key={selected + ":" + detail.generation}
                    agent={c.id}
                    base={detail.generation}
                    blocked={unsaved || busy}
                    environment={app.workspace.environment}
                    rights={rights}
                    publish={(source) =>
                      run(async () => {
                        await api({
                          action: "restore-agent",
                          id: c.id,
                          base: detail.generation,
                          source,
                        });
                        await refresh();
                        setNotice(
                          "Restored generation " +
                            source +
                            " as a new agent version.",
                        );
                      })
                    }
                  />
                )}
                {tab === "Source" && rights.source_sync && (
                  <Source
                    key={selected + detail.generation}
                    component={selected}
                    generation={detail.generation}
                    dirty={setSourceDirty}
                  />
                )}
                {tab === "Versions" && c.kind !== "agent" && (
                  <>
                    {detail.step_schema && (
                      <h3>Step schema history · v{String(c.config.version)}</h3>
                    )}
                    {!versions.length && (
                      <p>Version history requires persistent storage.</p>
                    )}
                    {versions.map((v) => (
                      <section key={v.revision}>
                        <b>
                          Revision {v.revision} · {v.origin}
                        </b>
                        <pre>{display(v.descriptor.config)}</pre>
                        {editable && (
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() => {
                              if (abandon()) {
                                setDraft(v.descriptor.config);
                                resetSchema((n) => n + 1);
                                setReview(undefined);
                                visitTab("Settings");
                              }
                            }}
                          >
                            Restore as draft
                          </Button>
                        )}
                      </section>
                    ))}
                  </>
                )}
                {tab === "References" && (
                  <>
                    {!references.length && <p>No linked components.</p>}
                    {references.map((k) => (
                      <RegistryButton
                        variant="ghost"
                        key={k}
                        className="item"
                        onClick={() => navigate(category(k), k)}
                      >
                        {label(k)}
                        <ChevronRight size={15} />
                      </RegistryButton>
                    ))}
                  </>
                )}
              </section>
            ) : (
              <p>Select a component to inspect it.</p>
            )}
          </div>
        </div>
      )}
    </ConsoleShell>
  );
}
