import { useEffect, useState } from "react";
import { api, type Detail, type Rights } from "../../api";
import type { Step } from "./WorkflowView";
import { StepTest } from "./StepTest";
import { title } from "../../triggeredWorkflows";
import { AgentModel } from "../agents/AgentSettings";
import { Button } from "@accord360/ui";

export function WorkflowInspector({
  step,
  loop,
  children,
  open,
  rights,
  refresh,
}: {
  step: Step;
  loop: boolean;
  children: React.ReactNode;
  open: (key: string) => void;
  rights: Rights;
  refresh: () => Promise<void>;
}) {
  const [detail, setDetail] = useState<Detail>();
  const [agent, setAgent] = useState<Detail>();
  const [model, setModel] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    let mounted = true;
    const target = step.targets.find((k) => k.startsWith("agent/"));
    api<Detail>({ action: "detail", key: step.key })
      .then((d) => {
        if (mounted) setDetail(d);
      })
      .catch((e) => {
        if (mounted) setError(e.message);
      });
    if (target)
      api<Detail>({ action: "detail", key: target })
        .then((d) => {
          if (mounted) {
            setAgent(d);
            setModel(d.model ?? "");
          }
        })
        .catch((e) => {
          if (mounted) setError(e.message);
        });
    return () => {
      mounted = false;
    };
  }, [step.key]);
  return (
    <>
      <h3>{loop ? "Loop decision" : "Workflow step"}</h3>
      <h2 title={step.id}>{title(step.id)}</h2>
      {loop && step.repeat_limit != null && (
        <p>Up to {step.repeat_limit} iterations. The condition is checked after each pass.</p>
      )}
      {children}
      {step.iteration && (
        <>
          <h3>For Each</h3>
          <dl>
            <div>
              <dt>Items</dt>
              <dd>
                {step.iteration.items.kind === "list"
                  ? "Output list"
                  : `Range ${step.iteration.items.start} to ${step.iteration.items.end} (exclusive), step ${step.iteration.items.step}`}
              </dd>
            </div>
            <div>
              <dt>Execution</dt>
              <dd>
                {step.iteration.concurrency === 1
                  ? "Sequential"
                  : "Parallel · up to " + step.iteration.concurrency}
              </dd>
            </div>
            <div>
              <dt>On error</dt>
              <dd>
                {step.iteration.collect_errors ? "Collect item errors" : "Stop"}
              </dd>
            </div>
          </dl>
          <small>Results are collected in input order.</small>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {detail && (
        <>
          <small>Registered in code · Read only</small>
          <dl>
            {Object.entries(detail.component.config)
              .filter(([k]) => k !== "next")
              .map(([k, v]) => (
                <div key={k}>
                  <dt>{k}</dt>
                  <dd>{String(v)}</dd>
                </div>
              ))}
          </dl>
          {detail.step_schema && (
            <details>
              <summary>
                Step schemas · v{String(detail.component.config.version)}
              </summary>
              {["input_schema", "output_schema"].map((k) => (
                <div key={k}>
                  <b>{k === "input_schema" ? "Input" : "Output"}</b>
                  <pre
                    style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}
                  >
                    {JSON.stringify(
                      detail.step_schema?.config[k] ?? undefined,
                      null,
                      2,
                    ) ?? "Registered contract"}
                  </pre>
                </div>
              ))}
              <p>Review and edit shared schemas in Step details.</p>
            </details>
          )}
          <Button size="sm" variant="secondary" onClick={() => open(step.key)}>
            Step details
          </Button>
          {step.targets.length > 0 && (
            <>
              <h3>Shared components</h3>
              {step.targets.map((k) =>
                /^(agent|workflow|tool)\//.test(k) ? (
                  <Button variant="ghost" key={k} onClick={() => open(k)}>
                    {k}
                  </Button>
                ) : (
                  <p key={k}>{k}</p>
                ),
              )}
            </>
          )}
          {agent?.model && (
            <>
              <p>Publishing here affects this agent wherever it runs.</p>
              <AgentModel
                detail={agent}
                rights={rights}
                blocked={false}
                model={model}
                select={setModel}
                published={refresh}
              />
            </>
          )}
          <StepTest detail={detail} />
        </>
      )}
    </>
  );
}
