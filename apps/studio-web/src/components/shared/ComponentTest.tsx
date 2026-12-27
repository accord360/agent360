import { useEffect, useState } from "react";
import { api, type Detail, type Rights } from "../../api";
import { agentTests } from "../../api/playground";
import { TestPanel } from "./TestPanel";
import { modelLabel } from "../agents/ModelSelector";
import { StepTest } from "../workflows/StepTest";
export function ComponentTest({
  detail,
  rights,
}: {
  detail: Detail;
  rights: Rights;
}) {
  const [modelError, setModelError] = useState("");
  const [model, setModel] = useState<Detail>();
  const { kind, id } = detail.component;
  useEffect(() => {
    let current = true;
    if (kind === "agent" && detail.model && rights.execute)
      api<Detail>({ action: "detail", key: "model/" + id })
        .then((d) => {
          if (current) setModel(d);
        })
        .catch(() => {
          if (current)
            setModelError(
              "Direct model testing is unavailable. Check model access and reload.",
            );
        });
    return () => {
      current = false;
    };
  }, [detail, rights.execute]);
  if (kind === "step") return <StepTest detail={detail} />;
  function panel(d: Detail) {
    const type = d.component.kind,
      sample = d.test_input;
    const disabledReason = !rights.execute
      ? "Execute permission required."
      : type !== "workflow" && !rights.live_confirmation
        ? "A compatible harness with live confirmation is required."
        : sample == null
          ? type === "workflow"
            ? "Only approved pure workflows without approvals or external calls can run here."
            : "This component is not enabled for isolated testing or your access is limited."
          : undefined;
    return (
      <TestPanel
        kind={type}
        disabledReason={disabledReason}
        initialInput={
          typeof sample === "string"
            ? sample
            : JSON.stringify(sample ?? {}, null, 2)
        }
        onRun={async (input) => {
          const body = { key: type + "/" + id, base: d.generation, input };
          let ticket: string | undefined;
          if (type !== "workflow") {
            if (
              !confirm(
                "Run published " +
                  body.key +
                  "? This may call a real provider, incur charges or execute real tools. Use the agent Playground for an isolated test.",
              )
            )
              throw Error("Cancelled before execution.");
            ticket = (
              await agentTests<{ proof: string }>({
                op: "live",
                kind: "component-test",
                body,
              })
            ).proof;
          }
          return (
            await api<{ output: unknown }>({
              action: "test-component",
              key: body.key,
              base: body.base,
              config: { input },
              ticket,
            })
          ).output;
        }}
      />
    );
  }
  return (
    <>
      {kind === "agent" && (
        <p>
          Agent tests use published instructions and enabled tools. Direct model
          tests send the input alone. Both may use the configured provider and
          incur charges. No chat message is posted.
        </p>
      )}
      {panel(detail)}
      {modelError && <p role="alert">{modelError}</p>}
      {model && (
        <>
          <h3>Selected model · {modelLabel(detail.model!, detail.profiles)}</h3>
          {panel(model)}
        </>
      )}
    </>
  );
}
