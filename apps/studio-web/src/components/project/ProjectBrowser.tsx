import {WorkspaceAccess} from "../composition/WorkspaceAccess";
import {RetiredWorkflow} from "../composition/AuthoringContext";
import type { App } from "../../api";
import type { Sources } from "../../api/checkout";
import { Card, TextField } from "@accord360/ui";
import { Link, useSearch } from "@tanstack/react-router";
import { ArrowUpRight, FolderTree, Search } from "lucide-react";
import {
  groupProject,
  type ProjectEntry,
  type ProjectKind,
  type ProjectSection,
} from "../../api/project-components";
import { KindIcon } from "../Collection";
import { useSession } from "../Studio";
import "./ProjectBrowser.css";
import { LocalEditor, Repository } from "../source/LocalEditor";

const editors = {
  agent: "/agents",
  workflow: "/workflows",
  step: "/steps",
  tool: "/tools",
} as const;

function Entry({
  item,
  q,
  kind,
}: {
  item: ProjectEntry;
  q?: string;
  kind?: string;
}) {
  const label = (
    <span>
      {item.name}
      {item.version && <small> v{item.version}</small>}
    </span>
  );
  return (
    <li>
      {!Object.hasOwn(editors, item.kind) ? (
        <strong>{label}</strong>
      ) : (
        <Link
          to={editors[item.kind as keyof typeof editors]}
          search={{
            component: item.key,
            tab: item.kind === "workflow" ? "graph" : undefined,
          }}
        >
          {label}
          <ArrowUpRight size={15} aria-hidden />
        </Link>
      )}
      {item.files.map((file) => (
        <code key={file}>{file}</code>
      ))}
      {item.source && (
        <>
          <small>{item.key}</small>
          {!!item.references?.length && (
            <details>
              <summary>Related components · {item.references.length}</summary>
              {item.references.map((k) =>
                k.startsWith("workflow/") ? (
                  <div key={k}>
                    <Link
                      to="/workflows"
                      search={{ component: k, tab: "graph" }}
                    >
                      {k}
                    </Link>
                  </div>
                ) : ["table", "workspace", "sandbox"].includes(
                    k.split("/")[0],
                  ) ? (
                  <div key={k}>
                    <Link
                      to="/components"
                      search={{ kind: k.split("/")[0], component: k }}
                    >
                      {k}
                    </Link>
                  </div>
                ) : (
                  <code key={k}>{k}</code>
                ),
              )}
            </details>
          )}
          {item.reason ? (
            <>
              <small>{item.reason}</small>
              <Link
                to="/components"
                search={{ component: item.key, kind, q, section: item.section }}
              >
                Inspect definition
              </Link>
            </>
          ) : (
            <Link
              to="/components"
              search={{ kind, component: item.key, q, section: item.section }}
            >
              Review source <ArrowUpRight size={14} />
            </Link>
          )}
        </>
      )}
      {item.kind === "surface" && (
        <div className="project-relations">
          {item.owners.length ? "Attached to" : "No visible attachments"}
          {item.owners.map((owner) => (
            <Link
              key={owner.key}
              to="/agents"
              search={{ component: owner.key, tab: "surfaces" }}
            >
              {owner.name}
            </Link>
          ))}
        </div>
      )}
      {item.usages.length > 0 && (
        <div className="project-relations">
          Used in
          {item.usages.map((usage) => (
            <Link key={usage.key} to="/steps" search={{ component: usage.key }}>
              {usage.name}
            </Link>
          ))}
        </div>
      )}
    </li>
  );
}

export function ProjectList({
  project,
  section,
  kind,
  search,
}: {
  project?: ProjectEntry[];
  section?: ProjectSection;
  kind?: ProjectKind;
  search: string;
}) {
  if (!project)
    return (
      <p role="status">
        Project components are unavailable. Connect to a local project with a
        valid Studio binding map.
      </p>
    );
  if (!project.length)
    return (
      <p role="status">
        No registered project components are visible with your access.
      </p>
    );
  const selected =
    section ?? project.find((i) => i.kind === kind)?.section ?? "components";
  const groups = groupProject(project, search, selected);
  const labels = {
    components: "Authored components",
    settings: "Settings and relationships",
    system: "System and development",
  } as const;
  const total = groups.reduce((sum, g) => sum + g.entries.length, 0);
  const visible = groups.filter((g) => !kind || kind === g.kind);
  const q = search || undefined;
  return (
    <>
      {project.some((i) => i.section) && (
        <nav aria-label="Source sections" className="project-filters">
          {(Object.keys(labels) as ProjectSection[]).map((s) => {
            const count = groupProject(project, search, s).reduce(
              (n, g) => n + g.entries.length,
              0,
            );
            if (!project.some((i) => (i.section ?? "components") === s))
              return null;
            return (
              <Link
                key={s}
                to="/components"
                search={{ section: s, q }}
                aria-current={selected === s ? "page" : undefined}
              >
                {labels[s]} <small>{count}</small>
              </Link>
            );
          })}
        </nav>
      )}
      <nav aria-label="Component groups" className="project-filters">
        <Link
          to="/components"
          search={{ section: selected, q }}
          activeOptions={{ exact: true }}
          aria-current={!kind ? "page" : undefined}
        >
          All <small>{total}</small>
        </Link>
        {groups.map((g) => (
          <Link
            key={g.kind}
            to="/components"
            search={{ section: selected, kind: g.kind, q }}
            activeOptions={{ exact: true }}
            aria-current={kind === g.kind ? "page" : undefined}
          >
            {g.title} <small>{g.entries.length}</small>
          </Link>
        ))}
      </nav>
      {search.trim() && !visible.some((g) => g.entries.length) ? (
        <p role="status">
          No matching components.{" "}
          <Link to="/components" search={{ section: selected, kind }}>
            Clear search
          </Link>
        </p>
      ) : (
        <div className="project-groups" data-focused={!!kind}>
          {visible.map((g) => {
            const limit = g.kind === "workflow" ? 8 : g.kind === "step" ? 6 : 4;
            const preview = !kind && !search.trim() && g.entries.length > limit;
            return (
              <section key={g.kind} aria-labelledby={"project-" + g.kind}>
                <Card className="project-group">
                  <header>
                    <KindIcon kind={g.kind} />
                    <h2 id={"project-" + g.kind}>{g.title}</h2>
                    <small>{g.entries.length}</small>
                    {preview && (
                      <Link
                        to="/components"
                        search={{ section: selected, kind: g.kind }}
                        aria-label={"View all " + g.title}
                      >
                        View all
                      </Link>
                    )}
                  </header>
                  {g.entries.length ? (
                    <ul>
                      {(preview ? g.entries.slice(0, limit) : g.entries).map(
                        (item) => (
                          <Entry key={item.key} item={item} kind={kind} q={q} />
                        ),
                      )}
                    </ul>
                  ) : (
                    <p>
                      {search.trim() ? "No matches" : "No visible components"}
                    </p>
                  )}
                </Card>
              </section>
            );
          })}
        </div>
      )}
    </>
  );
}

export function StorageReview({
  sources,
  component,
  storage,
}: {
  storage?: App["storage"];
  sources: Sources;
  component: string;
}) {
  const fields = sources.entries[component]?.schema?.properties;

  const consumers = Object.entries(sources.entries)
    .filter(([, d]) => d.dependencies.includes(component))
    .map(([key]) => key);
  const descriptor = sources.entries[component];
  if (component.startsWith("sandbox/") && descriptor) {
    const network = fields?.network?.const;
    const timeout = fields?.timeout_ms?.const;
    const workspace = descriptor.dependencies.find((id) =>
      id.startsWith("workspace/"),
    );
    const limits = workspace
      ? sources.entries[workspace]?.schema?.properties
      : undefined;
    const measure = (value: unknown, unit: string) =>
      typeof value === "number" && Number.isSafeInteger(value) && value > 0
        ? `${value} ${unit}`
        : "Unavailable";
    return (
      <section className="storage-review" aria-label="Sandbox">
        <h3>Sandbox</h3>
        <dl>
          <div>
            <dt>Network</dt>
            <dd>{network === false ? "Disabled" : network === true ? "Enabled" : "Unavailable"}</dd>
          </div>
          <div>
            <dt>Timeout</dt>
            <dd>{measure(timeout, "ms")}</dd>
          </div>
          <div>
            <dt>Workspace input</dt>
            <dd>{measure(limits?.max_input_bytes?.const, "bytes")}</dd>
          </div>
          <div>
            <dt>Workspace output</dt>
            <dd>{measure(limits?.max_output_bytes?.const, "bytes")}</dd>
          </div>
          <div>
            <dt>File lifetime</dt>
            <dd>{measure(limits?.ttl_ms?.const, "ms")}</dd>
          </div>
        </dl>
        <p>Used by {consumers.join(", ") || "no active workflow"}</p>
      </section>
    );
  }
  if (component.startsWith("table/") && descriptor?.schema) {
    return (
      <section className="storage-review" aria-label="Table migration review">
        <h3>Table schema · version {descriptor.version}</h3>
        <p>
          {!storage
            ? "Schema status unavailable"
            : storage.ready_tables.includes(component)
              ? "Schema verified at startup"
              : "Schema declared only · no active binding"}
        </p>
        <p>
          References {descriptor.dependencies.join(", ") || "no other tables"}
        </p>
        <p>Used by {consumers.join(", ") || "no active workflow"}</p>
        <p>
          Review required fields and references before migration. Applying a
          source diff changes no rows or database schema. Deployment verifies
          compatibility and recovery separately.
        </p>
        <details>
          <summary>Running schema</summary>
          <pre>{JSON.stringify(descriptor.schema, null, 2)}</pre>
        </details>
      </section>
    );
  }
  if (!fields?.roles?.const || !Array.isArray(fields.adapters?.const))
    return null;
  const roles = Object.entries(fields.roles.const).filter(
    ([, value]) => typeof value === "string",
  );
  return (
    <section className="storage-review" aria-label="Storage policy">
      <h3>Storage policy</h3>
      <p>
        {!storage
          ? "Binding status unavailable"
          : storage.durable
            ? "Durable storage verified at startup"
            : "Volatile storage · changes are lost on restart"}
      </p>
      <p>
        Running build ·{" "}
        {fields.require_durable?.const
          ? "Durability required"
          : "Fixture allowed where authorized"}
      </p>
      <dl>
        {roles.map(([role, id]) => (
          <div key={role}>
            <dt>{role}</dt>
            <dd>{String(id)}</dd>
          </div>
        ))}
        <div>
          <dt>Allowed adapters</dt>
          <dd>{fields.adapters.const.join(", ")}</dd>
        </div>
        <div>
          <dt>Artifact retention</dt>
          <dd>
            {fields.artifact_retention_seconds?.const ?? "Unspecified"} seconds
          </dd>
        </div>
        <div>
          <dt>Used by</dt>
          <dd>{consumers.join(", ") || "No declared consumers"}</dd>
        </div>
      </dl>
      <p>
        Review affected bindings before deployment. Changing a store or
        shortening retention may require migration and recovery checks. Applying
        this diff updates source only. It cannot move or delete stored data.
      </p>
    </section>
  );
}

export function ProjectBrowser() {
  const { catalog, go, search, error, refresh, setSourceDirty } =
    useSession().editor;
  const { kind, component, section } = useSearch({ from: "/_studio" });
  const context = catalog.rights.checkout;
  if(component&&catalog.rights.full_catalog&&catalog.app.sources?.replacements?.[component])return <RetiredWorkflow app={catalog.app} rights={catalog.rights} requested={component}/>;
  const descriptor = component
    ? catalog.app.sources?.entries[component]
    : undefined;
  const key =
    descriptor?.writer === "trigger" ? "registration/triggers" : component;
  if (component && key && catalog.app.sources) {
    const reason = descriptor?.read_only ?? context?.blocked?.[key];
    return (
      <div className="workbench project-browser">
        <Link
          to="/components"
          search={{
            section: section ?? descriptor?.section,
            kind,
            q: search || undefined,
          }}
        >
          ← Project components
        </Link>
        <h2>{component}</h2>
        <Repository rights={catalog.rights} app={catalog.app} selected={key} />
        {(component.startsWith("workspace/") || component.startsWith("sandbox/")) && <WorkspaceAccess app={catalog.app} rights={catalog.rights} selected={component}/>}
        {(component.startsWith("storage/") ||
          component.startsWith("sandbox/") ||
          component.startsWith("table/")) && (
          <StorageReview
            sources={catalog.app.sources}
            component={component}
            storage={catalog.app.storage}
          />
        )}
        {reason ? (
          <>
            <p>{reason}</p>
            {descriptor?.schema && (
              <details>
                <summary>Public specification</summary>
                <pre>{JSON.stringify(descriptor.schema, null, 2)}</pre>
              </details>
            )}
          </>
        ) : context?.paths[key]?.length ? (
          <LocalEditor
            key={key + component}
            owner={key}
            context={context}
            dirty={setSourceDirty}
            refresh={refresh}
          />
        ) : (
          <p>
            Source unavailable. Verify writer permissions and rebuild after
            changing registrations.
          </p>
        )}
      </div>
    );
  }
  return (
    <div className="workbench project-browser">
      <div className="section-title">
        <div>
          <h1>Project components</h1>
          <p>
            <FolderTree size={15} aria-hidden /> {catalog.app.application} /
            agent360_src
          </p>
        </div>
        {!!catalog.project?.length && (
          <div className="search">
            <Search size={16} aria-hidden />
            <TextField
              type="search"
              aria-label="Search project components"
              placeholder="Search names or files"
              value={search}
              onChange={(e) =>
                void go({
                  to: "/components",
                  search: { section, kind, q: e.target.value || undefined },
                  replace: true,
                })
              }
            />
          </div>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
      <Repository rights={catalog.rights} app={catalog.app} />
      {context?.writable && context.paths["registration/triggers"] && (
        <p>
          <Link
            to="/components"
            search={{ component: "registration/triggers", kind: "trigger" }}
          >
            Create new, rename or retire a trigger
          </Link>
        </p>
      )}
      <ProjectList
        project={catalog.project}
        section={section}
        kind={kind}
        search={search}
      />
    </div>
  );
}
