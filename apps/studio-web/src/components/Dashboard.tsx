import { friendlyName } from "./Collection";
import { RegistryButton } from "@accord360/ui";

import { Button, Card, CardHeader, CardBody } from "@accord360/ui";
import {
  ArrowUpRight,
  ArrowRight,
  Bot,
  ChevronRight,
  MessageSquare,
  Workflow,
  Wrench,
  Play,
  GitBranch,
  Terminal,
} from "lucide-react";
import type { App, Item, Rights } from "../api";
import { Operations } from "./Operations";

type Props = {
  app: App;
  items: Item[];
  rights: Rights;
  browse: (category: string) => void;
  open: (key: string, chat?: boolean) => void;
  inspect: (id?: string) => void;
};
function related(items: Item[], kind: string, id: string) {
  return items.flatMap((item) => {
    if (item.kind !== kind) return [];
    try {
      const parts = JSON.parse(item.id);
      return Array.isArray(parts) && parts[0] === id ? [String(parts[1])] : [];
    } catch {
      return [];
    }
  });
}
export function Dashboard({
  app,
  items,
  rights,
  browse,
  open,
  inspect,
}: Props) {
  const byKind = (kind: string) => items.filter((i) => i.kind === kind);
  const agents = byKind("agent"),
    flows = byKind("workflow"),
    tools = byKind("tool");
  const stats = [
    { name: "Agents", icon: Bot },
    { name: "Workflows", icon: Workflow },
    { name: "Tools", icon: Wrench },
  ];
  return (
    <div className="workbench dashboard">
      <div className="section-title">
        <div>
          <h1>Dashboard</h1>
          <small>{friendlyName(app.application)}</small>
        </div>
        {rights.execute && agents.some((a) => !a.internal) && (
          <Button
            onClick={() => open(agents.find((a) => !a.internal)!.key, true)}
          >
            <Play />
            Open playground
          </Button>
        )}
      </div>
      {rights.traces && <Operations inspect={inspect} />}
      <div className="catalog-stats">
        {stats.map(({ name, icon: Icon }) => (
          <Card key={name}>
            <RegistryButton variant="ghost" onClick={() => browse(name)}>
              <span className="kind-icon">
                <Icon />
              </span>
              <span>{name}</span>
              <ArrowUpRight />
            </RegistryButton>
          </Card>
        ))}
      </div>
      <div className="dashboard-grid">
        <div className="dash-stack">
          <Card>
            <CardHeader>
              <h2>
                <Bot />
                Agents
              </h2>
              <Button variant="ghost" onClick={() => browse("Agents")}>
                View all <ArrowRight />
              </Button>
            </CardHeader>
            <CardBody>
              {agents.slice(0, 5).map((a) => (
                <div className="dash-row agent-row" key={a.key}>
                  <RegistryButton
                    variant="ghost"
                    className="dash-name"
                    onClick={() => open(a.key)}
                  >
                    <span className="agent-monogram" aria-hidden="true">
                      {a.id.slice(0, 2).toUpperCase()}
                    </span>
                    <span>{a.name || friendlyName(a.id)}</span>
                  </RegistryButton>
                  {rights.execute && !a.internal && (
                    <Button
                      variant="secondary"
                      aria-label={"Test " + a.id}
                      onClick={() => open(a.key, true)}
                    >
                      <MessageSquare />
                      Playground
                    </Button>
                  )}
                </div>
              ))}
              {!agents.length && <p>No agents available.</p>}
            </CardBody>
          </Card>
          <Card>
            <CardHeader>
              <h2>
                <Wrench />
                Tools
              </h2>
              <Button variant="ghost" onClick={() => browse("Tools")}>
                View all <ArrowRight />
              </Button>
            </CardHeader>
            <CardBody>
              {tools.slice(0, 4).map((t) => (
                <RegistryButton
                  variant="ghost"
                  key={t.key}
                  className="dash-row"
                  onClick={() => open(t.key)}
                >
                  <Terminal />
                  <span className="dash-name">{friendlyName(t.id)}</span>
                  <ChevronRight />
                </RegistryButton>
              ))}
              {!tools.length && <p>No tools available.</p>}
            </CardBody>
          </Card>
        </div>
        <div className="dash-stack">
          <Card>
            <CardHeader>
              <h2>
                <Workflow />
                Workflows
              </h2>
              <Button variant="ghost" onClick={() => browse("Workflows")}>
                View all <ArrowRight />
              </Button>
            </CardHeader>
            <CardBody>
              {flows.slice(0, 6).map((w) => {
                const count = related(items, "step", w.id).length;
                return (
                  <RegistryButton
                    variant="ghost"
                    className="dash-row"
                    key={w.key}
                    onClick={() => open(w.key)}
                  >
                    <GitBranch />
                    <span className="dash-name">{friendlyName(w.id)}</span>
                    <small>
                      {count} {count === 1 ? "step" : "steps"}
                    </small>
                    <ChevronRight />
                  </RegistryButton>
                );
              })}
              {!flows.length && <p>No workflows available.</p>}
            </CardBody>
          </Card>
        </div>
      </div>
    </div>
  );
}
