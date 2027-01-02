import { useEffect, useState } from "react";
import { Link } from "@tanstack/react-router";
import { Button, NativeSelect, NativeSelectOption, TextField } from "@accord360/ui";
import { ArrowLeft, ChevronRight, RefreshCw } from "lucide-react";
import type { Detail } from "../../api";
import { componentRuns, inspectRun, type Run, type Trace } from "../../api/runs";
import { pageSize, statuses } from "../../runQuery";
import { Status, formatTime, duration, summary } from "./Runs";
import { useExchange } from "./Exchange";
import { ExecutionInspector } from "./ExecutionInspector";

const empty = { source: "", id: "", status: "", hours: 0 };
type Page = { runs: Run[]; next: number | null };

export function runContext(run: Run) {
  const failure = run.status === "failed";
  const step = run.failed_step || run.diagnostic?.operation;
  return [run.workflow, "Generation " + run.generation,
    step && (run.failed_step ? "Failed step " : "Operation ") + step,
    summary(run) || (failure && !step ? "Failure details unavailable" : "")
  ].filter(Boolean).join(" · ");
}

export function acceptsSource(source: string, result: Page & {applied_source?:string}) {
  return !source || (source === result.applied_source && result.runs.every(run => run.source === source));
}

export function ComponentRuns({ scope, detail }: { scope: string; detail: Detail }) {
  const [draft, setDraft] = useState("");
  const [filters, filter] = useState(empty);
  const [anchor, setAnchor] = useState(Date.now);
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<Page>();
  const [error, setError] = useState("");
  const [id, select] = useState("");
  const workflow = detail.component.id;
  const agent = detail.component.kind === "agent" ? workflow : undefined;

  function change(next: typeof empty) {
    filter(next);
    setOffset(0);
    setPage(undefined);
    setError("");
    setAnchor(Date.now());
  }
  useEffect(() => {
    let current = true;
    setError("");
    setPage(undefined);
    componentRuns(scope, workflow, offset, {
      id: filters.id, status: filters.status, source: filters.source || undefined,
      since: filters.hours ? anchor - filters.hours * 3600000 : undefined,
    }).then(result => {
      if (!current) return;
      if (acceptsSource(filters.source, result)) setPage(result);
      else setError("Source filtering unavailable on this server. Select All sources to view history.");
    }).catch(() => {
      if (current) setError(filters.source ?
        "Could not load filtered runs. Select All sources to retry or check trace access." :
        "Could not load runs. Check trace access and the harness version.");
    });
    return () => { current = false; };
  }, [scope, workflow, offset, filters, anchor]);

  if (id) return <RunDetail key={id} id={id} agent={agent}
    trigger={scope.startsWith("route/") ? detail.graph?.entries?.[0] : undefined}
    back={() => select("")} />;
  return (
    <section className="component-runs" aria-label="Recent runs">
      <div className="inspect-heading">
        <h3>Recent runs</h3>
        <Button variant="secondary" size="sm" onClick={() => change({ ...filters })}>
          <RefreshCw size={14} /> Refresh
        </Button>
      </div>
      <form className="run-filters" onSubmit={e => {
        e.preventDefault();
        change({ ...filters, id: draft.trim() });
      }}>
        <TextField aria-label="Run ID" placeholder="Exact run ID" value={draft}
          onChange={e => setDraft(e.target.value)} />
        {agent && <NativeSelect aria-label="Run source" value={filters.source}
          onChange={e => change({ ...filters, source: e.target.value })}>
          <NativeSelectOption value="">All sources</NativeSelectOption>
          {["Slack","Web","Workflow"].map(source => <NativeSelectOption key={source} value={source}>{source}</NativeSelectOption>)}
        </NativeSelect>}
        <NativeSelect aria-label="Run status" value={filters.status}
          onChange={e => change({ ...filters, status: e.target.value, id: draft.trim() })}>
          <NativeSelectOption value="">All statuses</NativeSelectOption>
          {statuses.map(s => <NativeSelectOption key={s} value={s}>{s.replaceAll("_", " ")}</NativeSelectOption>)}
        </NativeSelect>
        <NativeSelect aria-label="Time range" value={String(filters.hours)}
          onChange={e => change({ ...filters, hours: Number(e.target.value), id: draft.trim() })}>
          <NativeSelectOption value="0">All time</NativeSelectOption>
          <NativeSelectOption value="1">Last hour</NativeSelectOption>
          <NativeSelectOption value="24">Last 24 hours</NativeSelectOption>
          <NativeSelectOption value="168">Last 7 days</NativeSelectOption>
          <NativeSelectOption value="720">Last 30 days</NativeSelectOption>
        </NativeSelect>
        <Button type="submit" variant="secondary">Apply</Button>
        <Button type="button" variant="ghost" onClick={() => { setDraft(""); change({ ...empty }); }}>Clear</Button>
      </form>
      {error ? <p role="alert">{error}</p> : !page ? <p role="status">Loading runs…</p> :
        !page.runs.length ? <p role="status">No runs match these filters.</p> :
          <div className="inspect-table">
            <table>
              <thead><tr><th>Created</th><th>Run ID</th><th>Status</th>
                <th>Duration</th><th>{agent ? "Run summary" : "Agent"}</th><th>Source</th><th /></tr></thead>
              <tbody>
                {page.runs.map(run => (
                  <tr key={run.id} onClick={() => select(run.id)}>
                    <td>{formatTime(run.created_ms)}</td>
                    <td><button onClick={() => select(run.id)} title={run.id}>{run.id}</button></td>
                    <td><Status run={run} /></td>
                    <td>{duration(run.duration_ms)}</td>
                    <td>{agent ? <div className="run-summary">{runContext(run)}</div> : run.agent || "—"}</td>
                    <td>{run.source || "—"}</td><td><ChevronRight size={16} /></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>}
      {page && (offset > 0 || page.runs.length > 0) && (
        <div className="inspect-heading">
          <small aria-live="polite">Page {1 + offset / pageSize} · {page.runs.length} runs</small>
          <div className="inspect-actions">
            <Button variant="secondary" disabled={!offset} onClick={() => setOffset(Math.max(0, offset - pageSize))}>Previous</Button>
            <Button variant="secondary" disabled={page.next == null} onClick={() => setOffset(page.next!)}>Next</Button>
          </div>
        </div>
      )}
    </section>
  );
}

function RunDetail({ id, agent, trigger, back }: {
  id: string;
  agent?: string;
  trigger?: NonNullable<NonNullable<Detail["graph"]>["entries"]>[number];
  back: () => void;
}) {
  const [trace, setTrace] = useState<Trace>();
  const exchange = useExchange(agent ? undefined : trace);
  const [reload, setReload] = useState(0);
  const [error, setError] = useState(false);
  useEffect(() => {
    let current = true;
    setError(false);
    setTrace(undefined);
    inspectRun(id).then(t => { if (current) setTrace(t); })
      .catch(() => { if (current) setError(true); });
    return () => { current = false; };
  }, [id, reload]);
  return (
    <section className="component-runs" aria-label="Run details">
      <div className="inspect-heading">
        <Button variant="ghost" onClick={back}><ArrowLeft size={15} /> Back to runs</Button>
        <div className="inspect-actions">
          <Button variant="secondary" onClick={() => setReload(n => n + 1)}>Refresh</Button>
          <Link to="/runs/$runId" params={{ runId: id }} search={{}}>Open trace</Link>
        </div>
      </div>
      <code>{id}</code>
      {error ? <p role="alert">Could not inspect this run.</p> :
        !trace ? <p role="status">Loading execution…</p> : (
          <>
            <div className="inspect-actions">
              <Status run={trace} />
              <small>{formatTime(trace.created_ms)} · {duration(trace.duration_ms)} · {trace.workflow}</small>
            </div>
            {summary(trace) && <p>{summary(trace)}</p>}
            <ExecutionInspector flow={trace.flow} exchange={exchange} agent={agent} trigger={trigger} />
          </>
        )}
    </section>
  );
}
