import { RegistryButton } from "@accord360/ui";
import { stepLibrary } from "../stepLibrary";
import { useEffect, useState } from "react";
import {
  Button,
  Card,
  CardHeader,
  CardBody,
  StatusBadge,
  Skeleton,
} from "@accord360/ui";
import {
  ArrowUpRight,
  ArrowRight,
  Activity,
  Bot,
  Boxes,
  ChevronRight,
  MessageSquare,
  Workflow,
  Wrench,
  Play,
  GitBranch,
  Terminal,
} from "lucide-react";
import type { App, Item, Rights } from "../api";
import { listRuns, type Run } from "../api/runs";
import { DeploymentPanel } from "./project/DeploymentPanel";
import { HarnessActivity } from "./HarnessActivity";
import { label } from "./Collection";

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
function statusTone(value: string) {
  switch (value.toLowerCase()) {
    case "succeeded":
      return "success";
    case "failed":
    case "timedout":
      return "danger";
    case "running":
    case "queued":
      return "info";
    default:
      return "warning";
  }
}
// Include only timestamped runs. Keep the distribution anchored to the latest
// observed run so a quiet workspace does not imply a live polling interval.
function RunVolume({ runs }: { runs: Run[] }) {
  const latest = runs[0]?.created_ms;
  if (!latest) return null;
  const interval = 5 * 60_000;
  const end = (Math.floor(latest / interval) + 1) * interval;
  const start = end - 12 * interval;
  const buckets = Array.from({ length: 12 }, () => 0);
  for (const run of runs) {
    if (run.created_ms && run.created_ms >= start && run.created_ms < end)
      buckets[Math.floor((run.created_ms - start) / interval)]++;
  }
  const max = Math.max(1, ...buckets);
  const format = (ms: number) =>
    new Date(ms).toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  return (
    <figure className="run-volume">
      <figcaption>
        Run starts · 5 min intervals{" "}
        <span>
          {new Date(latest).toLocaleDateString(undefined, {
            month: "short",
            day: "numeric",
          })}
        </span>
      </figcaption>
      <div className="bars">
        {buckets.map((count, i) => (
          <div
            key={i}
            title={format(start + i * interval) + " · " + count + " runs"}
          >
            <span>{count || ""}</span>
            <i style={{ height: Math.max(2, (count / max) * 42) + "px" }} />
          </div>
        ))}
      </div>
      <div className="axis">
        <span>{format(start)}</span>
        <span>{format(end)}</span>
      </div>
    </figure>
  );
}
function Recent({ inspect }: { inspect: Props["inspect"] }) {
  const [runs, setRuns] = useState<Run[]>();
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    listRuns()
      .then((data) => {
        if (current) setRuns(data.runs);
      })
      .catch((e) => {
        if (current) setError(e.message);
      });
    return () => {
      current = false;
    };
  }, []);
  const recent = runs?.filter((r) => r.created_ms).slice(0, 5);
  const counts = new Map<string, number>();
  for (const r of runs ?? [])
    counts.set(r.status, (counts.get(r.status) ?? 0) + 1);
  return (
    <Card className="activity-card">
      <CardHeader>
        <h2>
          <Activity />
          Run activity
        </h2>
        <Button variant="ghost" onClick={() => inspect()}>
          Runs &amp; traces <ArrowRight />
        </Button>
      </CardHeader>
      <CardBody>
        {error ? (
          <p role="alert">{error}</p>
        ) : !runs ? (
          <Skeleton className="h-24 w-full" />
        ) : !runs.length ? (
          <p>No visible runs yet. Send a message to an agent to start a run.</p>
        ) : (
          <>
            <div className="dashboard-counts">
              <strong>{runs.length}</strong>
              <small>
                {runs.length === 200
                  ? "latest visible runs"
                  : runs.length === 1
                    ? "visible run"
                    : "visible runs"}
              </small>
              {[...counts].map(([status, count]) => (
                <StatusBadge key={status} tone={statusTone(status)}>
                  {count} {status}
                </StatusBadge>
              ))}
            </div>
            {recent?.length ? (
              <>
                <RunVolume runs={runs} />
                <h3>Recent runs</h3>
                {recent.map((r) => (
                  <RegistryButton
                    variant="ghost"
                    key={r.id}
                    className="dash-row run-row"
                    onClick={() => inspect(r.id)}
                    title={"Inspect trace " + r.id}
                  >
                    <span className="dash-name">
                      {r.workflow}
                      <small>
                        {r.agent ?? "Workflow"} · {r.id.slice(0, 8)}
                      </small>
                    </span>
                    <time dateTime={new Date(r.created_ms!).toISOString()}>
                      {new Date(r.created_ms!).toLocaleString(undefined, {
                        month: "short",
                        day: "numeric",
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </time>
                    <StatusBadge tone={statusTone(r.status)}>
                      {r.status}
                    </StatusBadge>
                    <ChevronRight />
                  </RegistryButton>
                ))}
              </>
            ) : (
              <p>
                Earlier runs have no recorded start time. Open Runs &amp; traces
                to inspect them.
              </p>
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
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
    { name: "Agents", icon: Bot, count: agents.length },
    { name: "Workflows", icon: Workflow, count: flows.length },
    { name: "Tools", icon: Wrench, count: tools.length },
    { name: "Steps", icon: GitBranch, count: stepLibrary(items).length },
  ];
  return (
    <div className="workbench dashboard">
      <div className="section-title">
        <div>
          <h1>Dashboard</h1>
          <small>
            {app.release} · Generation {app.generation}
          </small>
        </div>
        {rights.execute && agents.some((a) => !a.internal) && (
          <Button onClick={() => inspect()}>
            <Play />
            Open playground
          </Button>
        )}
      </div>
      <div className="catalog-stats">
        {stats.map(({ name, icon: Icon, count }) => (
          <Card key={name}>
            <RegistryButton variant="ghost" onClick={() => browse(name)}>
              <span className="kind-icon">
                <Icon />
              </span>
              <span>
                {name}
                <strong>{count}</strong>
              </span>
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
                    <span>{a.name || label(a.id)}</span>
                  </RegistryButton>
                  {rights.execute && !a.internal && (
                    <Button
                      variant="secondary"
                      aria-label={"Chat with " + a.id}
                      onClick={() => open(a.key, true)}
                    >
                      <MessageSquare />
                      Chat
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
                  <span className="dash-name">{label(t.id)}</span>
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
                    <span className="dash-name">{label(w.id)}</span>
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
        {rights.traces && <Recent inspect={inspect} />}
      </div>
      {rights.reviewed_deployment && (
        <DeploymentPanel
          key={JSON.stringify([app.workspace, app.application, app.generation])}
        />
      )}
      {rights.traces && <HarnessActivity />}
    </div>
  );
}
