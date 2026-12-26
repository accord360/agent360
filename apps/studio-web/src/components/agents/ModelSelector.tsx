import { NativeSelect, NativeSelectOption } from "@accord360/ui";
import type { Profiles } from "../../api";

export function modelLabel(id: string, profiles?: Profiles | null) {
  const p = profiles?.eligible.find((entry) => entry.value === id);
  if (p) return p.label + " · " + p.model;
  return profiles ? "Unavailable selection" : id;
}
export function canTest(
  mode: string,
  published: string,
  draft: string,
  choices: string[],
) {
  return (
    (mode === "draft" || choices.includes(published)) &&
    (mode === "published" || choices.includes(draft))
  );
}
const reasons: Record<string, string> = {
  thinking: "This model cannot use the requested thinking setting.",
  reasoning_effort: "This reasoning level is unavailable.",
  binding_unavailable: "Check the configured provider binding.",
  missing_tool: "A required tool is unavailable.",
  output_limit: "Reduce the output token limit.",
  inference_options: "Check provider options.",
  tool_calls: "Tool calls lack compatible evidence.",
  structured_output: "Structured output lacks compatible evidence.",
};
export function ModelSelector({
  profiles,
  choices,
  model,
  select,
  label,
  disabled,
}: {
  profiles?: Profiles | null;
  choices: string[];
  model: string;
  select: (id: string) => void;
  label: string;
  disabled: boolean;
}) {
  const chosen = profiles?.eligible.find((p) => p.value === model);
  const missing = !choices.includes(model);
  const notes =
    chosen &&
    [
      chosen.calls + " calls maximum",
      chosen.max_output_tokens && chosen.max_output_tokens + " output tokens",
      chosen.thinking &&
        "Thinking " + JSON.stringify(chosen.thinking).replace(/[{}"]/g, ""),
      chosen.temperature != null && "Temperature " + chosen.temperature,
      chosen.top_p != null && "Top p " + chosen.top_p,
      chosen.reasoning_effort && "Reasoning " + chosen.reasoning_effort,
      {
        ordinary: "Standard checks · no live evidence required",
        offline: "Offline evidence",
        live: "Live evidence",
      }[chosen.evidence],
    ].filter(Boolean);
  return (
    <>
      <NativeSelect
        aria-label={label}
        value={model}
        disabled={
          disabled || choices.length === 0 || (!missing && choices.length === 1)
        }
        onChange={(e) => select(e.target.value)}
      >
        {missing && (
          <NativeSelectOption disabled value={model}>
            Unavailable selection
          </NativeSelectOption>
        )}
        {choices.map((id) => (
          <NativeSelectOption key={id} value={id}>
            {modelLabel(id, profiles)}
          </NativeSelectOption>
        ))}
      </NativeSelect>
      {notes && <small role="status">{notes.join(" · ")}</small>}
      {missing && (
        <span role="alert">
          {choices.length
            ? "Selection expired. Review a compatible profile."
            : "No compatible profiles. Check provider access and required capabilities, then reload."}
        </span>
      )}
      {!!profiles?.excluded.length && (
        <details open={missing}>
          <summary>Unavailable profiles</summary>
          {profiles.excluded.map((p) => (
            <p key={p.key}>
              {p.key} ·{" "}
              {reasons[p.reason] ??
                "Verify support for " + p.reason.replaceAll("_", " ") + "."}
            </p>
          ))}
        </details>
      )}
    </>
  );
}
