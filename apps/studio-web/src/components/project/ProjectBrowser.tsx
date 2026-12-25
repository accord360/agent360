import { Card, TextField } from "@accord360/ui";
import { Link, useSearch } from "@tanstack/react-router";
import { ArrowUpRight, FolderTree, Search } from "lucide-react";
import {
  groupProject,
  type ProjectEntry,
  type ProjectKind,
} from "../../api/project-components";
import { KindIcon } from "../Collection";
import { useSession } from "../Studio";
import "./ProjectBrowser.css";
import { Repository } from "../source/LocalEditor";

const editors = {
  agent: "/agents",
  workflow: "/workflows",
  step: "/steps",
  tool: "/tools",
} as const;

function Entry({ item }: { item: ProjectEntry }) {
  const label = (
    <span>
      {item.name}
      {item.version && <small> v{item.version}</small>}
    </span>
  );
  return (
    <li>
      {item.kind === "surface" ? (
        <strong>{label}</strong>
      ) : (
        <Link
          to={editors[item.kind]}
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
  kind,
  search,
}: {
  project?: ProjectEntry[];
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
  const groups = groupProject(project, search);
  const total = groups.reduce((sum, g) => sum + g.entries.length, 0);
  const visible = groups.filter((g) => !kind || kind === g.kind);
  const q = search || undefined;
  return (
    <>
      <nav aria-label="Component groups" className="project-filters">
        <Link
          to="/components"
          search={{ q }}
          activeOptions={{ exact: true }}
          aria-current={!kind ? "page" : undefined}
        >
          All <small>{total}</small>
        </Link>
        {groups.map((g) => (
          <Link
            key={g.kind}
            to="/components"
            search={{ kind: g.kind, q }}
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
          <Link to="/components" search={{ kind }}>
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
                        search={{ kind: g.kind }}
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
                          <Entry key={item.key} item={item} />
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

export function ProjectBrowser() {
  const { catalog, go, search, error } = useSession().editor;
  const { kind } = useSearch({ from: "/_studio" });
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
                  search: { kind, q: e.target.value || undefined },
                  replace: true,
                })
              }
            />
          </div>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
      <Repository rights={catalog.rights} app={catalog.app} />
      <ProjectList project={catalog.project} kind={kind} search={search} />
    </div>
  );
}
