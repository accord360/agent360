import { useRef, type ReactNode } from "react";
import {
  ArrowDown,
  ArrowUp,
  Bot,
  BotMessageSquare,
  Braces,
  CheckCheck,
  Layers,
  Plus,
  Text,
  Trash2,
} from "lucide-react";
import {
  Button,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
  Textarea,
  TextField,
  useThemeAttributes,
} from "@accord360/ui";
import { maxSteps, type StepInput } from "../../api/creation";
import { RegistryChoice } from "../shared/RegistryChoice";

const types = {
  agent: { label: "Call agent", icon: Bot },
  "new-agent": { label: "Create and call agent", icon: BotMessageSquare },
  project: { label: "Run project step", icon: Layers },
  field: { label: "Extract event field", icon: Braces },
  format: { label: "Format text", icon: Text },
  approval: { label: "Request approval", icon: CheckCheck },
};

export function StepSummary({
  step,
  agent,
}: {
  step: StepInput;
  agent: string;
}) {
  const { label, icon: Icon } = types[step.kind];
  const name =
    step.kind === "agent" || step.kind === "project"
      ? step.id
      : step.kind === "new-agent"
        ? agent
        : step.kind === "field"
          ? step.pointer
          : step.kind === "approval"
            ? step.reviewer
            : "";
  return (
    <li>
      <Icon />
      <span>
        {label}
        {name && <small>{name}</small>}
      </span>
    </li>
  );
}

type Props = {
  steps: StepInput[];
  update: (steps: StepInput[]) => void;
  agents: string[];
  project: string[];
  message: boolean;
  agentFields: ReactNode;
};
export function WorkflowSteps({
  steps,
  update,
  agents,
  project,
  message,
  agentFields,
}: Props) {
  const theme = useThemeAttributes();
  const list = useRef<HTMLElement>(null);
  const focusNext = useRef<number | null>(null);
  const choices: StepInput[] = [
    { kind: "agent", id: "" },
    { kind: "new-agent" },
    { kind: "project", id: "" },
    { kind: "field", pointer: "" },
    { kind: "format", template: "{{input}}" },
    { kind: "approval", reviewer: "" },
  ];
  const hasNewAgent = steps.some((s) => s.kind === "new-agent");
  function allowed(step: StepInput) {
    switch (step.kind) {
      case "agent":
        return agents.length > 0;
      case "project":
        return project.length > 0;
      case "field":
        return !message && !steps.some((s) => s.kind === "field");
      case "new-agent":
        return !hasNewAgent;
      default:
        return true;
    }
  }
  function move(index: number, by: number) {
    const next = steps.slice();
    const [step] = next.splice(index, 1);
    next.splice(index + by, 0, step);
    update(next);
  }
  function field(step: StepInput, set: (step: StepInput) => void) {
    switch (step.kind) {
      case "agent":
      case "project": {
        const isAgent = step.kind === "agent";
        return (
          <RegistryChoice
            required
            label={isAgent ? "Agent" : "Project step"}
            placeholder={isAgent ? "Select agent" : "Select a text step"}
            options={(isAgent ? agents : project).map((key) => ({
              key,
              name: key,
            }))}
            value={step.id}
            change={(id) => set({ ...step, id })}
          />
        );
      }
      case "new-agent":
        return agentFields;
      case "field":
        return (
          <label>
            JSON pointer
            <TextField
              required
              maxLength={256}
              placeholder="/lead/name"
              value={step.pointer}
              onChange={(e) => set({ ...step, pointer: e.target.value })}
            />
            <small>
              Select a field from the incoming event. A missing field stops the
              workflow.
            </small>
          </label>
        );
      case "format":
        return (
          <label>
            Text template
            <Textarea
              required
              rows={3}
              maxLength={4096}
              value={step.template}
              onChange={(e) => set({ ...step, template: e.target.value })}
            />
            <small>Insert {"{{input}}"} once for the previous result.</small>
          </label>
        );
      case "approval":
        return (
          <label>
            Reviewer ID
            <TextField
              required
              maxLength={128}
              placeholder="demo-owner"
              value={step.reviewer}
              onChange={(e) => set({ ...step, reviewer: e.target.value })}
            />
            <small>Wait for this reviewer to approve before continuing.</small>
          </label>
        );
    }
  }
  return (
    <section ref={list} aria-label="Workflow steps" className="rust-sequence">
      <div className="rust-step-bar">
        <strong>Steps</strong>{" "}
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              type="button"
              variant="secondary"
              disabled={steps.length >= maxSteps}
            >
              <Plus size={16} />
              Add step
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent
            {...theme}
            className={theme.className + " rust-step-menu"}
            align="end"
            onCloseAutoFocus={(event) => {
              const index = focusNext.current;
              if (index === null) return;
              focusNext.current = null;
              event.preventDefault();
              const row =
                list.current?.querySelectorAll<HTMLElement>(".rust-step")[
                  index
                ];
              row?.scrollIntoView({ block: "nearest" });
              row
                ?.querySelector<HTMLElement>("input,textarea,select")
                ?.focus({ preventScroll: true });
            }}
          >
            {choices.filter(allowed).map((step) => {
              const { label, icon: Icon } = types[step.kind];
              return (
                <DropdownMenuItem
                  key={step.kind}
                  onSelect={() => {
                    focusNext.current =
                      step.kind === "field" ? 0 : steps.length;
                    update(
                      step.kind === "field"
                        ? [step, ...steps]
                        : [...steps, step],
                    );
                  }}
                >
                  <Icon size={16} />
                  {label}
                </DropdownMenuItem>
              );
            })}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <small>
        {message
          ? "The message starts as text. A reply sends the final result."
          : "Each step receives the previous result. The first step receives the event as JSON text unless you extract a field."}
      </small>
      {steps.map((step, index) => {
        const { label, icon: Icon } = types[step.kind];
        const pinned = step.kind === "field";
        const required = message && step.kind === "new-agent";
        return (
          <div
            className="rust-step"
            role="group"
            aria-label={`Step ${index + 1} · ${label}`}
            key={index + "-" + step.kind}
          >
            <div className="rust-step-head">
              <Icon size={16} />
              <strong>
                {index + 1}. {label}
              </strong>
              <Button
                type="button"
                variant="ghost"
                aria-label={`Move step ${index + 1} up`}
                disabled={index === 0 || steps[index - 1]?.kind === "field"}
                onClick={() => move(index, -1)}
              >
                <ArrowUp size={16} />
              </Button>
              <Button
                type="button"
                variant="ghost"
                aria-label={`Move step ${index + 1} down`}
                disabled={pinned || index === steps.length - 1}
                onClick={() => move(index, 1)}
              >
                <ArrowDown size={16} />
              </Button>
              {!required && (
                <Button
                  type="button"
                  variant="ghost"
                  aria-label={`Remove step ${index + 1}`}
                  onClick={() => update(steps.filter((_, i) => i !== index))}
                >
                  <Trash2 size={15} />
                </Button>
              )}
            </div>
            {field(step, (value) =>
              update(steps.map((s, i) => (i === index ? value : s))),
            )}
          </div>
        );
      })}
      {steps.length >= maxSteps && (
        <small>Maximum of {maxSteps} steps reached.</small>
      )}
    </section>
  );
}
