import { Link } from "@tanstack/react-router";
import { Button, NativeSelect, NativeSelectOption, Textarea, TextField } from "@accord360/ui";
import { Play, Plus } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, type Detail, type Rights } from "../../api";
import { agentTests } from "../../api/playground";
import {
  available, builtIn, evaluate, parseCase, rules, validateEval,
  type Case, type Evaluation, type Report,
} from "../../evaluations";
import { ExecutionInspector } from "../runs/ExecutionInspector";
import { useLibrary } from "./testLibrary";

type Result = {
  requested: number;
  status: "Running" | "Passed" | "Failed" | "Error";
  report?: Report;
  message?: string;
  evaluation: Evaluation;
};

export function testVersion(requested: number, report?:Report) {
  return Number.isSafeInteger(report?.tested_generation)
    ? "Tested generation " + report!.tested_generation
    : "Requested generation " + requested + " · Execution version unconfirmed";
}

export function batchSummary(total:number, passed:number, failed:number, errors:number) {
  const remaining = total - passed - failed - errors;
  return (remaining ? "Stopped. " : "") + passed + " passed · " + failed + " assertion failures · " +
    errors + " execution errors · " + remaining + " unrun";
}

export function AutomatedTests({ scope, selected, detail, rights }: {
  scope: string; selected: string; detail: Detail; rights: Rights;
}) {
  const { kind, id } = detail.component;
  const agent = kind === "agent";
  const key = kind + "/" + id;
  const binding = selected.startsWith("route/");
  const cases = useLibrary<Case>(scope, binding ? JSON.stringify([selected, key]) : key);
  const evals = useLibrary<Evaluation>(scope);
  const checks = [builtIn, ...evals.rows.filter(e => available(e.rule, agent))];
  const sample = detail.test_input;
  const example: Case = {
    id: "example", name: "Registered example", evalId: builtIn.id,
    format: typeof sample === "string" ? "text" : "json",
    input: typeof sample === "string" ? sample : JSON.stringify(sample ?? {}, null, 2),
  };
  const suite = sample == null ? cases.rows : [example, ...cases.rows];
  const [edit, setEdit] = useState<Case>();
  const [results, setResults] = useState<Record<string, Result>>({});
  const [active, select] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const alive = useRef(false);
  const stop = useRef(false);
  useEffect(() => {
    alive.current = true;
    return () => { alive.current = false; stop.current = true; };
  }, []);

  const reason = !rights.execute ? "Execute permission required." :
    sample == null ? agent ? "Enable an approved default-loop agent test input in the harness." :
      "Only registered pure workflows without approvals or external calls can run here." :
      agent && !rights.live_confirmation ? "Update the harness to confirm live execution." : "";
  const check = (c: Case) => checks.find(e => e.id === c.evalId);
  const invalid = (c: Case) => {
    const evaluation = check(c);
    if (!evaluation) return "Select an available eval.";
    if (!c.name.trim()) return "Enter a test name.";
    try { parseCase(c); } catch (e) { return e instanceof SyntaxError ? "Enter valid JSON." : "Enter an input up to 16 KiB."; }
    return validateEval(evaluation);
  };
  const reset = () => { select(""); setResults({}); setNotice(""); };
  async function run(batch: Case[]) {
    if (busy || reason || batch.some(invalid)) return;
    const requested = detail.generation;
    if (agent && !confirm("Run " + batch.length + " published agent test(s) for " + id + " at generation " + requested +
      "? Each may call the configured provider, incur charges and execute enabled tools.")) {
      setNotice("Cancelled before execution.");
      return;
    }
    reset();
    stop.current = false;
    setBusy(true);
    setNotice("");
    let passed = 0, failed = 0, errors = 0;
    try {
      for (const c of batch) {
        if (!alive.current || stop.current) break;
        const evaluation = check(c)!;
        select(c.id);
        setResults(prev => ({ ...prev, [c.id]: { status: "Running", evaluation, requested } }));
        let report: Report | undefined;
        let result: Result;
        try {
          const body = { key, base: detail.generation, input: parseCase(c) };
          const ticket = agent ? (await agentTests<{ proof: string }>({
            op: "live", kind: "component-test", body,
          })).proof : undefined;
          if (!alive.current) return;
          report = await api<Report>({ action: "test-component", key, base: body.base,
            config: { input: body.input }, ticket });
          const ok = evaluate(evaluation, report);
          result = { requested, status: ok ? "Passed" : "Failed", report, evaluation };
          if (ok) passed++; else failed++;
        } catch (error) {
          errors++;
          result = { requested, status: "Error", report, evaluation,
            message: error instanceof Error ? error.message : "The test could not run." };
        }
        if (!alive.current) return;
        setResults(prev => ({ ...prev, [c.id]: result }));
      }
    } finally {
      if (alive.current) {
        setBusy(false);
        setNotice(batchSummary(batch.length, passed, failed, errors));
      }
    }
  }

  const current = suite.find(c => c.id === active);
  const result = current && results[current.id];
  const blocked = !cases.ready || !evals.ready || !!reason;
  return (
    <section className="test-library" aria-label="Automated tests">
      <div className="inspect-heading">
        <h3>Automated tests</h3>
        <div className="inspect-actions">
          {!busy && <Link to="/evals" search={{ component: selected }}>Manage evals</Link>}
          <Button variant="secondary" disabled={blocked || !!edit || busy}
            onClick={() => setEdit({ ...example, id: "", name: "" })}>
            <Plus size={15} /> New test
          </Button>
          {busy ? <Button variant="secondary" onClick={() => {
            stop.current = true;
            setNotice("Stopping after the current test.");
          }}>Stop after current</Button> :
            <Button disabled={blocked || !!edit || !suite.length || suite.some(invalid)}
              onClick={() => void run(suite)}><Play size={15} /> Run all</Button>}
        </div>
      </div>
      <p>{agent ? <>Published agent <strong>{id}</strong> · Generation {detail.generation} · {suite.length} cases in suite.
        Each test may execute enabled tools and incur provider charges.</> :
        binding ? "Tests run the bound workflow directly. The trigger is bypassed." :
        "Tests run the published workflow with the input saved on each case."}</p>
      {reason && <p role="status">{reason}</p>}
      {(cases.error || evals.error) && <p role="alert">{cases.error || evals.error}</p>}
      {notice && <p role="status">{notice}</p>}
      {edit && (
        <form className="case-editor" onSubmit={event => {
          event.preventDefault();
          if (invalid(edit)) return;
          const value = { ...edit, name: edit.name.trim(), id: edit.id || crypto.randomUUID() };
          if (cases.save([...cases.rows.filter(c => c.id !== edit.id), value])) {
            setEdit(undefined);
            reset();
          }
        }}>
          <label>Test name<TextField required maxLength={100} value={edit.name}
            onChange={e => setEdit({ ...edit, name: e.target.value })} /></label>
          <label>Input format<NativeSelect value={edit.format}
            onChange={e => setEdit({ ...edit, format: e.target.value as Case["format"] })}>
            <NativeSelectOption value="text">Text</NativeSelectOption>
            <NativeSelectOption value="json">JSON</NativeSelectOption>
          </NativeSelect></label>
          <label>Test input<Textarea rows={5} maxLength={16384} required value={edit.input}
            onChange={e => setEdit({ ...edit, input: e.target.value })} /></label>
          <label>Eval<NativeSelect value={edit.evalId}
            onChange={e => setEdit({ ...edit, evalId: e.target.value })}>
            {!check(edit) && <NativeSelectOption value={edit.evalId}>Missing eval</NativeSelectOption>}
            {checks.map(e => <NativeSelectOption key={e.id} value={e.id}>{e.name}</NativeSelectOption>)}
          </NativeSelect></label>
          <small>Inputs are saved in this browser for this project and account. Use synthetic data only.</small>
          {invalid(edit) && <small>{invalid(edit)}</small>}
          <div className="inspect-actions">
            <Button type="submit" disabled={!!invalid(edit)}>Save test</Button>
            <Button type="button" variant="ghost" onClick={() => setEdit(undefined)}>Cancel</Button>
          </div>
        </form>
      )}
      {suite.map(c => (
        <div className="case-card" key={c.id} data-selected={active === c.id}>
          <div>
            <strong>{c.name}</strong>
            {agent && results[c.id] && <p>{testVersion(results[c.id].requested, results[c.id].report)}</p>}
            <p>{check(c)?.name ?? "Missing eval"} {invalid(c) && " · " + invalid(c)}</p>
          </div>
          <div className="inspect-actions">
            {results[c.id] && <span data-outcome={results[c.id].status.toLowerCase()}>{results[c.id].status}</span>}
            <Button variant="ghost" onClick={() => select(active === c.id ? "" : c.id)}>
              {active === c.id ? "Hide" : "Inspect"}
            </Button>
            {c.id !== "example" && <>
              <Button variant="ghost" disabled={busy || !!edit} onClick={() => setEdit(c)}>Edit</Button>
              <Button variant="ghost" disabled={busy || !!edit} onClick={() => {
                if (confirm("Delete this test?") && cases.save(cases.rows.filter(t => t.id !== c.id))) reset();
              }}>Delete</Button>
            </>}
            <Button variant="secondary" disabled={busy || !!edit || blocked || !!invalid(c)}
              onClick={() => void run([c])}>Run</Button>
          </div>
        </div>
      ))}
      {current && (
        <section className="case-detail" aria-label="Test details">
          <h3>{current.name}</h3>
          <details><summary>Test input</summary><pre>{current.input}</pre></details>
          {result && <>
            <p>{rules[result.evaluation.rule]} {result.evaluation.expected && <code>{result.evaluation.expected}</code>}</p>
            {result.message && <p role="alert">{result.message}</p>}
            {result.report && (
              <>
                {result.report.output !== undefined && <details open={result.status === "Failed"}>
                  <summary>Actual output</summary><pre>{typeof result.report.output === "string"
                    ? result.report.output : JSON.stringify(result.report.output, null, 2)}</pre>
                </details>}
                <ExecutionInspector flow={result.report.flow} agent={agent ? id : undefined}
                  trigger={binding ? detail.graph?.entries?.[0] : undefined} test />
              </>
            )}
          </>}
        </section>
      )}
    </section>
  );
}
