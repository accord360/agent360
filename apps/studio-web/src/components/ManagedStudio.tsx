import { RegistryChoice } from "./shared/RegistryChoice";
import { Button, TextField } from "@accord360/ui";
import { useState } from "react";
import { api, type Config } from "../api";
import { Instructions } from "./agents/Instructions";
import { controlPlane, type Project, type Results } from "../managed";

export type Discovery = { projects: Project[]; server: string };
const client = controlPlane((key, body) =>
  api({ action: "managed", key, config: body as Config }),
);
function choice(
  label: string,
  values: string[],
  value: string,
  set: (s: string) => void,
) {
  return (
    <RegistryChoice
      label={label}
      placeholder={"Select " + label}
      value={value}
      change={set}
      options={values.map((key) => ({ key, name: key }))}
    />
  );
}
function scope(p: Project) {
  return [p.tenant, p.project, p.environment].map(encodeURIComponent).join("/");
}
export function ManagedStudio({ projects, server }: Discovery) {
  const [key, setKey] = useState("");
  const project = projects.find((p) => scope(p) === key);
  return (
    <main className="panel editor">
      <h1>Managed Studio</h1>
      <p>{server}</p>
      <Button
        onClick={async () => {
          await api({ action: "disconnect" });
          location.reload();
        }}
      >
        Disconnect
      </Button>
      {choice(
        "Organization / project / environment",
        projects.map(scope),
        key,
        (v) => {
          if (!key || confirm("Switch project and discard any unsaved edits?"))
            setKey(v);
        },
      )}
      {project && <Workspace key={key} project={project} />}
    </main>
  );
}
function Workspace({ project }: { project: Project }) {
  const [apps, setApps] = useState(project.applications);
  const [app, setApp] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [requestId, setId] = useState(() => crypto.randomUUID());
  async function create() {
    setBusy(true);
    try {
      const next = await client.request(
        project,
        name,
        "create",
        { application: name },
        requestId,
      );
      setApps(next.applications);
      setApp(name);
      setName("");
      setError("");
      setId(crypto.randomUUID());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      {choice("Application", apps, app, (v) => {
        if (!app || confirm("Discard any unsaved edits?")) setApp(v);
      })}
      {!app && project.grants.includes("edit") && (
        <>
          <TextField
            aria-label="Application name"
            value={name}
            disabled={busy}
            onChange={(e) => {
              setName(e.target.value);
              setId(crypto.randomUUID());
            }}
          />
          <Button disabled={busy || !name.trim()} onClick={create}>
            Create application
          </Button>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {app && <Release key={app} project={project} app={app} />}
    </>
  );
}
function Release({ project, app }: { project: Project; app: string }) {
  const [agent, setAgent] = useState(""),
    [prompt, setPrompt] = useState(""),
    [model, setModel] = useState(""),
    [tool, setTool] = useState(""),
    [binding, setBinding] = useState("");
  const [workflow, setWorkflow] = useState(""),
    [steps, setSteps] = useState<string[]>([]);
  const [preview, setPreview] = useState<Results["preview"]>();
  const [published, setPublished] = useState<number>();
  const [status, setStatus] = useState<Results["status"]>();
  const [runs, setRuns] = useState<Results["runs"]>([]);
  const [trace, setTrace] = useState<Results["trace"]>();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const [rollback, setRollback] = useState("");
  const registry = project.registry;
  const args = [project, app] as const;
  const allowed = (grant: Project["grants"][number]) =>
    project.grants.includes(grant);
  async function act(fn: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await fn();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  async function review() {
    setPreview(await client.request(...args, "preview", {}));
  }
  async function refresh() {
    setStatus(await client.request(...args, "status", {}));
  }
  return (
    <fieldset disabled={busy}>
      <h2>
        {app} · {project.environment}
      </h2>
      {error && <p role="alert">{error}</p>}
      {registry && allowed("edit") && (
        <>
          <h3>New agent</h3>
          <TextField
            aria-label="Agent name"
            value={agent}
            onChange={(e) => setAgent(e.target.value)}
          />
          <Instructions
            value={prompt}
            change={setPrompt}
            editable
            busy={busy}
          />
          {choice("Model", registry.models, model, setModel)}
          {choice("Tool", registry.tools, tool, setTool)}
          {choice("Binding", registry.bindings, binding, setBinding)}
          <Button
            disabled={!agent || !prompt.trim() || !model}
            onClick={() =>
              act(async () => {
                await client.request(...args, "agent", {
                  name: agent,
                  prompt,
                  model,
                  tools: tool ? [tool] : [],
                  bindings: binding ? [binding] : [],
                });
                setAgent("");
                setPrompt("");
                await review();
              })
            }
          >
            Create agent
          </Button>
          <h3>New workflow</h3>
          <TextField
            aria-label="Workflow name"
            value={workflow}
            onChange={(e) => setWorkflow(e.target.value)}
          />
          {choice(
            "Add step",
            [
              ...registry.steps,
              ...(preview?.components
                .filter((c) => c.kind === "agent")
                .map((c) => c.id) ?? []),
            ],
            "",
            (v) => {
              if (v) setSteps([...steps, v]);
            },
          )}
          <p>{steps.join(" → ")}</p>
          <Button onClick={() => setSteps(steps.slice(0, -1))}>
            Remove last step
          </Button>
          <Button
            disabled={!workflow || !steps.length}
            onClick={() =>
              act(async () => {
                await client.request(...args, "workflow", {
                  name: workflow,
                  steps,
                });
                setSteps([]);
                setWorkflow("");
                await review();
              })
            }
          >
            Create workflow
          </Button>
        </>
      )}
      {(allowed("edit") || allowed("publish")) && (
        <Button onClick={() => act(review)}>Preview revision</Button>
      )}
      {preview && (
        <>
          <h3>
            {scope(project)} / {app} · Revision {preview.revision}
          </h3>
          <pre>{JSON.stringify(preview.components, null, 2)}</pre>
          {allowed("publish") && (
            <Button
              onClick={() =>
                act(async () => {
                  const release = await client.request(...args, "publish", {
                    revision: preview.revision,
                  });
                  setPublished(release.revision);
                  setPreview(undefined);
                })
              }
            >
              Publish revision {preview.revision}
            </Button>
          )}
        </>
      )}
      {allowed("deploy") && (
        <>
          {published && (
            <Button
              onClick={() =>
                act(async () => {
                  const latest = await client.request(...args, "deploy", {
                    revision: published,
                  });
                  setStatus({ ...status, latest });
                })
              }
            >
              Deploy revision {published}
            </Button>
          )}
          <Button onClick={() => act(refresh)}>Refresh deployment</Button>
          <p>
            Active revision {status?.active ?? "unknown"} · Latest request{" "}
            {status?.latest?.state ?? "unknown"}
          </p>
          <TextField
            aria-label="Rollback revision"
            value={rollback}
            onChange={(e) => setRollback(e.target.value)}
          />
          <Button
            disabled={!/^[1-9][0-9]*$/.test(rollback)}
            onClick={() =>
              act(async () => {
                const latest = await client.request(...args, "rollback", {
                  revision: Number(rollback),
                });
                setStatus({ ...status, latest });
              })
            }
          >
            Roll back to revision {rollback}
          </Button>
        </>
      )}
      {allowed("inspect") && (
        <>
          <Button
            onClick={() =>
              act(async () =>
                setRuns(await client.request(...args, "runs", {})),
              )
            }
          >
            Load runs
          </Button>
          {runs.map((r) => (
            <Button
              key={r.run}
              onClick={() =>
                act(async () =>
                  setTrace(
                    await client.request(...args, "trace", { run: r.run }),
                  ),
                )
              }
            >
              Revision {r.revision} · {r.run}
            </Button>
          ))}
          {trace && <pre>{JSON.stringify(trace, null, 2)}</pre>}
        </>
      )}
    </fieldset>
  );
}
