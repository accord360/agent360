import { NewComponent } from "./NewComponent";
import { CreateRust } from "./source/CreateRust";
import { RuntimeSchedules } from "./workflows/RuntimeSchedules";
import {
  Button,
  Checkbox,
  RegistryButton,
  Textarea,
  TextField,
} from "@accord360/ui";
import {
  ArrowLeft,
  ChevronRight,
  GitCompare,
  Plus,
} from "lucide-react";
import { Link,useSearch } from "@tanstack/react-router";
import { AuthoringContext,RetiredWorkflow } from "./composition/AuthoringContext";
import { api } from "../api";
import { detailTabs, sections } from "../navigation";
import { title as surfaceTitle } from "../triggeredWorkflows";
import { AgentAccess, AgentNavigation } from "./agents/AgentNavigation";
import { Playground } from "./agents/Playground";

import { WorkspaceAccess } from "./composition/WorkspaceAccess";
import { LinkedSettings, settingsReason } from "./agents/LinkedSettings";
import { AgentModel } from "./agents/AgentSettings";
import { AgentTools } from "./agents/AgentTools";
import { AgentSurfaces } from "./agents/AgentSurfaces";
import { AgentVersions } from "./agents/AgentVersions";
import { Instructions } from "./agents/Instructions";
import { Collection, KindIcon, friendlyName, label } from "./Collection";
import { RegisteredSettings } from "./RegisteredSettings";
import { ComponentTest } from "./shared/ComponentTest";
import { AutomatedTests } from "./shared/AutomatedTests";
import { ComponentRuns } from "./runs/ComponentRuns";
import { testScope } from "../evaluations";
import { SchemaField } from "./shared/SchemaField";
import { LocalEditor, Repository, SourcePicker } from "./source/LocalEditor";
import { SettingsComparison } from "./source/SettingsComparison";
import { Composition } from "./composition/Composition";
import { AccessPanel } from "./composition/Access";
import { Source } from "./source/Source";
import { Sync } from "./source/Sync";
import { address, category, useSession, type DraftReview } from "./Studio";
import { BuiltinDetail } from "./workflows/BuiltinSteps";
import { ControlEditor, type Settings } from "./workflows/ControlEditor";
import { TriggerSettings } from "./workflows/Triggers";
import { StepUsage, WorkflowView } from "./workflows/WorkflowView";
function display(value: unknown) {
  return typeof value === "string" ? value : JSON.stringify(value, null, 2);
}
export function CatalogPage() {
 const query=useSearch({from:"/_studio"});
  const {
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
    library,
    selectedGroup,
    preference,
    canEdit,
    editable,
    name,
    binding,
    displayName,
    visitTab,
    visitSource,
    catalog,
  } = useSession().editor;
  if(!selected&&query.component&&rights.full_catalog&&app.sources?.replacements?.[query.component])return <RetiredWorkflow app={app} rights={rights} requested={query.component}/>;
  const linkedSettings = c?.kind === "agent" && rights.linked && selected
    ? rights.checkout?.agentSettings?.[selected]
    : undefined;
  const promptKey = prompt && "prompt/" + prompt.component.id;
  const sourceKeys = [
    selected,
    ...(promptKey ? [promptKey] : []),
    ...(rights.checkout?.writers
      ? Object.keys(rights.checkout.paths).filter(
          (k) =>
            c?.kind === "agent" &&
            (k === "model/" + c.id ||
              k === "restore/" + c.id ||
              (["binding", "agent-tool"].includes(k.split("/")[0]) &&
                JSON.parse(k.split("/")[1])[0] === c.id)),
        )
      : []),
    "configuration/defaults",
  ];
  const mappedPrompt = !!(
    promptKey && rights.checkout?.paths[promptKey]?.length
  );
  const workflowPage =
    sections[group] === "/triggered-workflows" || sections[group] === "/workflows";
  const scope = testScope(app, rights.viewer);
  const inspectionKey = JSON.stringify([scope, selected, detail?.generation, c?.id]);
  const toolCount = c?.references.filter((key) => key.startsWith("agent-tool/")).length ?? 0;
  const enabledSurfaces = detail?.destinations
    ?.filter((row) => row.attached && row.enabled)
    .map((row) => surfaceTitle(row.name));
  const linkedSource = sourceKeys.some(
    (k) => rights.checkout?.paths[k]?.length,
  );
  const developerKeys = sourceKeys.filter(
    (key) => key !== promptKey && rights.checkout?.paths[key]?.length,
  );
  const relatedPrefix: Record<string, string> = {
    tools: "agent-tool/",
    surfaces: "binding/",
    versions: "restore/",
  };
  const prefix = relatedPrefix[tab.toLowerCase()];
  const reviewMapped = tab === "Instructions" ? mappedPrompt
    : tab === "Settings" ? developerKeys.length > 0
    : !!prefix && developerKeys.some((key) => key.startsWith(prefix));
  const preferred = query.review && relatedPrefix[query.review];
  const reviewKeys = preferred
    ? developerKeys.filter((key) => key.startsWith(preferred))
    : developerKeys;
  const sync = !rights.linked && rights.source_sync;
  const reviewing = c?.kind === "agent" && tab === "Settings" && !!query.review &&
    (rights.linked ? reviewKeys.length > 0 : sync);
  const showSettings = tab === "Settings" && !reviewing;
  const agentNav = c?.kind === "agent" && <AgentNavigation active={tab} visit={visitTab}
    tabs={detailTabs("agent", { instructions: !!prompt,
      playground: tab === "Playground" || (c.config.internal !== true && rights.execute) })} />;
  if (tab === "Playground" && c?.kind === "agent")
    return (
      <div className="agent-chat agent-view">{agentNav}
      <Playground
        key={JSON.stringify([
          app.workspace,
          app.server,
          app.application,
          rights.viewer,
          c.id,
        ])}
        agent={c.id}
        name={displayName}
      /></div>
    );
  return (
    <div className="workbench">
      {!selected && library && (
        <nav aria-label={library.label} className="catalog-library">
          {library.views.map((view) => (
            <Link
              key={view.path}
              to={view.path}
              search={{}}
              aria-current={sections[group] === view.path ? "page" : undefined}
            >
              {view.title}
            </Link>
          ))}
        </nav>
      )}
      <div className={selected ? "section-title" : "section-title catalog-title"}>
        {selected ? (
          <Button
            variant="ghost"
            onClick={() => navigate(group, "", search, true)}
          >
            <ArrowLeft size={16} />
            Back to {selectedGroup.title}
          </Button>
        ) : (
          <>
            <h1>{selectedGroup.title}</h1>
            {workflowPage && (
              <RuntimeSchedules
                key={JSON.stringify([
                  app.server, app.workspace, app.application, app.release, rights.viewer,
                ])}
              />
            )}
            {rights.edit && (
              <NewComponent
                key={preference}
                title={selectedGroup.title}
                items={components}
                preference={preference}
                query={search}
              />
            )}
            {sections[group] === "/triggers" &&
              rights.checkout?.writable &&
              rights.checkout.paths["registration/triggers"] && (
                <Button
                  onClick={() =>
                    void go({
                      to: "/components",
                      search: {
                        kind: "trigger",
                        component: "registration/triggers",
                      },
                    })
                  }
                >
                  <Plus size={16} />
                  New trigger
                </Button>
              )}
            {(sections[group] === "/agents" || workflowPage) &&
              rights.full_catalog &&
              (rights.edit || rights.source_author) &&
              app.sources && (
                <CreateRust
                  components={components}
                  key={JSON.stringify([
                    preference, app.generation, rights.checkout?.identity,
                  ])}
                  app={app}
                  rights={rights}
                  kind={workflowPage ? "route" : "agent"}
                />
              )}
          </>
        )}
      </div>
      {selected && tab === "Source" && (
        <Repository
          rights={rights}
          app={app}
          selected={editingPrompt ? promptKey : selected}
        />
      )}
      {error && <div role="alert">{error}</div>}
      {notice && <p role="status">{notice}</p>}
      <div>
        {!selected ? (
          <Collection
            playground={
              rights.execute
                ? (key) => navigate(0, key, search, false, true)
                : undefined
            }
            catalog={components}
            key={preference}
            preference={preference}
            title={selectedGroup.title}
            icon={selectedGroup.icon}
            items={items(group)}
            search={search}
            onSearch={(q) => {
              void go({
                to: sections[group],
                search: { q: q || undefined },
                replace: true,
              });
            }}
            href={(key) =>
              address(category(key), key, category(key) === group ? search : "")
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
          <section className={c.kind === "agent" ? "panel editor agent-view" : "panel editor"}>
            <header className="component-header">
              <KindIcon kind={binding ? "route" : c.kind} />
              <div>
                <h2>{displayName}</h2>
                {c.kind === "agent" && (
                  <small>
                    {c.config.internal ? "Internal" : "Surface-enabled"} ·{" "}
                  </small>
                )}
                <small>{binding?.caption ?? c.kind}</small>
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
                      : linkedSettings
                        ? "Edit via Git"
                        : canEdit
                        ? "Active"
                        : "Read only"}
                </span>
              )}
            </header>
            {agentNav || (<nav className="tabs detail-tabs" aria-label="Component details">
              {detailTabs(binding ? "route" : c.kind, {
                source: rights.source_sync || linkedSource,
              }).map((t) => (
                <RegistryButton
                  variant="ghost"
                  aria-pressed={tab === t}
                  key={t}
                  onClick={() => visitTab(t)}
                >
                  {t === "References" ? "Where used" : t}
                </RegistryButton>
              ))}
            </nav>)}
            {c.kind === "agent" && !reviewing && (
              <AgentAccess tab={tab} rights={rights} mapped={reviewMapped} review={visitSource}
                rust={rights.checkout?.paths[selected]?.some((path) => path.endsWith(".rs"))} />
            )}
            {c.kind === "agent" && showSettings && sync && (
              <RegistryButton variant="outline" onClick={visitSource}>
                Review developer files
              </RegistryButton>
            )}
            {c.kind === "agent" && showSettings && (
              <p className="agent-note">{toolCount} tool {toolCount === 1 ? "assignment" : "assignments"} · {
                c.config.internal ? "Internal only" : enabledSurfaces?.join(", ") ||
                  (enabledSurfaces ? "No active surfaces" : "Surface status unavailable")}</p>
            )}

            {!reviewing && rights.linked &&
              rights.checkout?.writers &&
              ["Tools", "Surfaces", "Settings", "Versions"].includes(tab) && (
                <div className="git-actions">
                  {sourceKeys
                    .filter(
                      (k) =>
                        rights.checkout?.paths[k] &&
                        !(app.sources?.entries[selected] && (k === "configuration/defaults" || k.startsWith("binding/"))) &&
                        (tab === "Tools"
                          ? k.startsWith("agent-tool/")
                          : tab === "Surfaces"
                            ? k.startsWith("binding/")
                            : tab === "Versions"
                              ? k.startsWith("restore/")
                              : k === "configuration/defaults" ||
                                k.startsWith("model/")),
                    )
                    .map((k) => (
                      <Link key={k} to="/components" search={{ component: k }}>
                        {k.startsWith("restore/")
                          ? "Restore version through Git"
                          : k.startsWith("agent-tool/") ? "Review tool assignment" : "Edit in Git · " + k}
                      </Link>
                    ))}
                  {c.kind === "trigger" &&
                    rights.checkout.paths["registration/triggers"] && (
                      <Link to="/components" search={{ component: selected }}>
                        Review trigger registration
                      </Link>
                    )}
                </div>
              )}
            {((c.kind === "workflow" && tab === "Graph") ||
              c.kind === "step") && (
              <WorkspaceAccess
                app={app}
                rights={rights}
                selected={binding?.destination ?? selected}
                hideEmpty={tab === "Graph"}
              />
            )}
            {tab !== "Tests" && tab !== "Runs" && !(c.kind === "agent" && tab === "Settings") && (
              <AuthoringContext selected={selected} detail={detail} items={components} app={app} rights={rights} tab={tab}/>
            )}
            {showSettings && c.kind === "agent" && rights.linked && (
              linkedSettings && rights.checkout ? (
                <LinkedSettings
                  key={selected + rights.checkout.identity}
                  initial={linkedSettings}
                  checkout={rights.checkout}
                  detail={detail}
                  setDirty={setSourceDirty}
                  applied={() => void run(async () => {
                    await refresh();
                    setNotice("Applied locally. Review the unstaged changes and rebuild the harness to activate them.");
                  })}
                />
              ) : <p role="status">{settingsReason(rights.checkout)}</p>
            )}
            {showSettings && detail.reviewed && (
              <SettingsComparison detail={detail} />
            )}
            {((c.kind === "agent" && tab === "Tools") ||
              (!binding && c.kind === "workflow" && tab === "Graph")) && (
              <RegistryButton
                variant="outline"
                onClick={() => visitTab("References")}
              >
                Explore reusable {c.kind === "agent" ? "tools" : "steps"}
              </RegistryButton>
            )}
            {c.kind === "agent" && tab === "Tools" && (
              <AgentTools
                key={inspectionKey}
                detail={detail}
                rights={rights}
                blocked={unsaved || busy}
                environment={app.workspace.environment}
                published={async () => {
                  await refresh();
                  setNotice("Tool assignment published.");
                }}
              />
            )}
            {c.kind === "agent" && tab === "Surfaces" && (
              <AgentSurfaces
                sources={app.sources}
                key={inspectionKey}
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
            {tab === "Runs" && (rights.traces ?
              <ComponentRuns key={inspectionKey} detail={detail} scope={selected} /> :
              <p role="status">Ask an administrator for trace access to view runs.</p>
            )}
            {tab === "Tests" && (rights.execute && rights.viewer ?
              <AutomatedTests key={inspectionKey} scope={scope} selected={selected}
                detail={detail} rights={rights} /> :
              <p role="status">{rights.viewer ? "Ask an administrator for execute access to run tests." : "Sign in to run tests."}</p>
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
              ((showSettings && !linkedSettings) || (editingPrompt && !mappedPrompt)) &&
              editor && (
                <>
                  {!editingPrompt && c.kind === "agent" && (
                    <div className="agent-general">
                      <h3>General settings</h3>
                      {canEdit && !editing && (
                        <Button variant="secondary" disabled={busy} onClick={() => setEditing(true)}>
                          Edit settings
                        </Button>
                      )}
                    </div>
                  )}
                  {!editingPrompt && c.kind === "agent" && detail.model && (
                    <AgentModel
                      key={inspectionKey}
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
                          Changes apply to every registration listed above for
                          this version. Leave a schema blank to keep the
                          registered contract alone. Tests use published
                          schemas.
                        </p>
                      </section>
                    ) : (
                      <p>
                        Schema access requires permission for every workflow and
                        step sharing this version.
                      </p>
                    ))}
                  {!editingPrompt && c.kind !== "agent" && canEdit && !editing && (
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
                                  !field || !editable || busy || changingModel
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
                              ? "Max model calls (configured)"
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
                              onChange={(e) => change(Number(e.target.value))}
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
                      Registered by the application. See Where used for
                      connected components.
                    </p>
                  )}
                  {rights.source_sync && (!dirty || review) && editable && (
                    <Sync
                      key={editorKey + editor.generation + (review?.id ?? "")}
                      component={editorKey}
                      generation={editor.generation}
                      id={review?.id}
                    />
                  )}
                  {rights.source_sync && c.kind === "agent" && detail.model && (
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
                              <pre>{display(editor.component.config[k])}</pre>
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
                              This offline fixture echoes the request. No live
                              model was called.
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
                          disabled={!dirty || changingModel || invalidSchema}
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
                                ? await api<Pick<DraftReview, "simulation">>({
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
            {showSettings && c.kind === "agent" && (
              <>
                <AuthoringContext selected={selected} detail={detail} items={components} app={app} rights={rights} tab={tab}/>
                <WorkspaceAccess app={app} rights={rights} selected={selected} hideEmpty />
              </>
            )}
            {tab === "Versions" && c.kind === "agent" && (
              <AgentVersions
                key={inspectionKey}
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
            {editingPrompt && mappedPrompt && rights.checkout && promptKey && (
              <LocalEditor
                key={promptKey}
                owner={promptKey}
                visual
                suggestion={
                  otherDirty || dirty ? String(draft.text ?? "") : undefined
                }
                context={rights.checkout}
                effective={String(prompt?.component.config.text ?? "")}
                dirty={setSourceDirty}
                refresh={refresh}
              />
            )}
            {reviewing && (
              <>
                <RegistryButton variant="outline" onClick={() => visitTab("Settings")}>
                  Back to agent settings
                </RegistryButton>
                <h3>Developer review</h3>
                <Repository rights={rights} app={app} selected={reviewKeys[0]} />
              </>
            )}
            {(tab === "Source" || reviewing) && rights.checkout && (
              <SourcePicker
                key={selected + (query.review ?? "")}
                keys={reviewing ? reviewKeys : sourceKeys}
                context={rights.checkout}
                effective={String(prompt?.component.config.text ?? "")}
                dirty={setSourceDirty}
                refresh={refresh}
              />
            )}
            {((tab === "Source" && rights.source_sync) || (reviewing && sync)) && (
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
            {tab === "Access" && (
              <AccessPanel
                workflow={
                  binding?.destination?.slice("workflow/".length) ?? c.id
                }
                trigger={binding?.trigger?.slice("trigger/".length)}
              />
            )}
            {tab === "References" && (
              <>
                {["workflow", "agent", "tool"].includes(c.kind) && (
                  <Composition key={selected} />
                )}
                {!!references.length && <h3>Related settings</h3>}
                {references.map((k) => (
                  <RegistryButton
                    variant="ghost"
                    key={k}
                    className="item"
                    onClick={() => navigate(category(k), k)}
                  >
                    {components.find((i) => i.key === k)?.name ??
                      friendlyName(k.slice(k.indexOf("/") + 1))}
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
  );
}
