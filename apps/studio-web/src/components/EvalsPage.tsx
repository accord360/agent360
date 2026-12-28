import { Link } from "@tanstack/react-router";
import { Button, TextField, Textarea, NativeSelect, NativeSelectOption } from "@accord360/ui";
import { Plus } from "lucide-react";
import { useState } from "react";
import { rules, testScope, validateEval, type Evaluation } from "../evaluations";
import { useLibrary } from "./shared/testLibrary";
import { useSession } from "./Studio";
import "./runs/Inspection.css";

export function EvalsPage() {
  const { app, rights, components, query } = useSession().editor;
  const scope = testScope(app, rights.viewer);
  const from = components.find(i => i.key === query.component);
  const to = from?.kind === "agent" ? "/agents" : from?.kind === "workflow" ? "/workflows" :
    from?.kind === "route" ? "/triggered-workflows" : undefined;
  return (
    <div className="workbench">
      {to && <Link to={to} search={{ component: from?.key, tab: "tests" }}>← Back to tests</Link>}
      {rights.execute && rights.viewer ? <Library key={scope} scope={scope} /> :
        <p role="alert">A signed-in viewer with execute access is required.</p>}
    </div>
  );
}

function Library({ scope }: { scope: string }) {
  const { rows, error, save, ready } = useLibrary<Evaluation>(scope);
  const [edit, setEdit] = useState<Evaluation>();
  const issue = edit && (validateEval(edit) ||
    (rows.some(e => e.id !== edit.id && e.name.toLowerCase() === edit.name.trim().toLowerCase())
      ? "Choose a unique name." : undefined));
  return (
    <section className="test-library">
      <div className="section-title">
        <h1>Evals</h1>
        <Button disabled={!ready || !!edit} onClick={() =>
          setEdit({ id: "", name: "", rule: "contains", expected: "" })}>
          <Plus size={16} /> New eval
        </Button>
      </div>
      <p>Define reusable checks for automated tests. Saved in this browser for your project and account. Use synthetic examples only.</p>
      {error && <p role="alert">{error}</p>}
      {edit && (
        <form className="case-editor" onSubmit={e => {
          e.preventDefault();
          if (issue) return;
          const value = { ...edit, name: edit.name.trim(), id: edit.id || crypto.randomUUID() };
          if (save([...rows.filter(r => r.id !== edit.id), value])) setEdit(undefined);
        }}>
          <h3>{edit.id ? "Edit eval" : "New eval"}</h3>
          <label>Name<TextField required maxLength={100} value={edit.name}
            onChange={e => setEdit({ ...edit, name: e.target.value })} /></label>
          <label>Check<NativeSelect value={edit.rule} onChange={e =>
            setEdit({ ...edit, rule: e.target.value as Evaluation["rule"], expected: "" })}>
            {Object.entries(rules).map(([id, name]) =>
              id !== "present" && <NativeSelectOption key={id} value={id}>{name}</NativeSelectOption>)}
          </NativeSelect></label>
          <label>Expected value<Textarea required maxLength={16384} rows={3}
            value={edit.expected} onChange={e => setEdit({ ...edit, expected: e.target.value })} /></label>
          {issue && <small>{issue}</small>}
          <div className="inspect-actions">
            <Button type="submit" disabled={!!issue}>Save eval</Button>
            <Button type="button" variant="ghost" onClick={() => setEdit(undefined)}>Cancel</Button>
          </div>
        </form>
      )}
      {!edit && ready && !rows.length && <p>Create an eval here, then assign it from an agent or workflow’s Tests tab.</p>}
      {rows.map(row => (
        <div className="case-card" key={row.id}>
          <div><strong>{row.name}</strong><p>{rules[row.rule]} · <code>{row.expected}</code></p></div>
          <div className="inspect-actions">
            <Button variant="secondary" disabled={!!edit} onClick={() => setEdit(row)}>Edit</Button>
            <Button variant="ghost" disabled={!!edit} onClick={() => {
              if (confirm("Delete this eval? Tests using it will need a replacement."))
                save(rows.filter(r => r.id !== row.id));
            }}>Delete</Button>
          </div>
        </div>
      ))}
    </section>
  );
}
