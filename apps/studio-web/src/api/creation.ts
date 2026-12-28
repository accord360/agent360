// Portable SDK templates. Both the browser preview and development writer use
// this module. Only the writer may resolve a project or apply changes.
export type AgentInput = {
  name: string;
  id: string;
  instructions: string;
  model: string;
  tools: string[];
};
export const maxSteps = 16;
export type StepInput =
  | { kind: "agent"; id: string }
  | { kind: "new-agent" }
  | { kind: "project"; id: string }
  | { kind: "field"; pointer: string }
  | { kind: "format"; template: string }
  | { kind: "approval"; reviewer: string };
export type Creation =
  | { kind: "agent"; agent: AgentInput }
  | {
      kind: "route";
      trigger: "webhook" | "schedule" | "message";
      id: string;
      time: string;
      // Single-surface proposals from older Studio clients remain valid.
      channel: string | string[];
      workflow: string;
      destination: "existing" | "call" | "inline" | "steps";
      steps?: StepInput[];
      agentId: string;
      agent: AgentInput;
    };
export type Inventory = Record<string, string>;
export function creationInventory(
  entries: import("./checkout").Sources["entries"],
): Inventory {
  return Object.fromEntries(
    Object.entries(entries)
      .filter(
        ([key, d]) =>
          (!key.startsWith("surface/") || d.registered) &&
          (!key.startsWith("model-choice/") ||
            d.schema?.["x-agent360-alternate-only"] !== true) &&
          (!key.startsWith("step-definition/") ||
            (d.schema?.["x-agent360-pure-text-step"] === true &&
              /^[a-z][a-z0-9]*(?:[-_][a-z0-9]+)*$/.test(key.slice(16)))),
      )
      .map(([key, d]) => [key, d.files[0]?.path ?? ""]),
  );
}

export type Additions = {
  imports: string[];
  declarations: string[];
  modules: Record<string, string>;
};
export const root = "src/agent360_src/";
export const entry = root + "project.rs";

export function slug(name: string) {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

function ensure(value: unknown, reason: string): asserts value {
  if (!value) throw new Error(reason);
}
function symbol(id: string) {
  ensure(
    typeof id === "string" &&
      /^[a-z][a-z0-9]*(?:[-_][a-z0-9]+)*$/.test(id) &&
      id.length <= 63,
    "Use a short lowercase ID starting with a letter. Separate words with hyphens or underscores.",
  );
  const ident = id.replaceAll("-", "_");
  ensure(
    !/^(?:as|async|await|break|const|continue|crate|dyn|else|enum|extern|false|fn|for|if|impl|in|let|loop|match|mod|move|mut|pub|ref|return|self|static|struct|super|trait|true|type|unsafe|use|where|while|abstract|become|box|do|final|gen|macro|override|priv|try|typeof|unsized|virtual|yield|project|inventory|builtins)$/.test(
      ident,
    ),
    "This ID is reserved. Choose another.",
  );
  return ident;
}

export function surfaceBinding(ids: string[], inventory: Inventory) {
  ensure(
    Array.isArray(ids) && ids.length > 0 && new Set(ids).size === ids.length,
    "Choose at least one surface and select each only once.",
  );
  for (const id of ids) {
    symbol(id);
    ensure(Object.hasOwn(inventory, "surface/" + id), "Choose a registered surface.");
  }
  return ".channels([" + ids.map((id) => JSON.stringify(id)).join(", ") + "])";
}

export function generate(input: Creation, inventory: Inventory): Additions {
  const imports: string[] = [],
    declarations: string[] = [];
  const modules: Record<string, string> = {};
  const added = new Set<string>();
  const requireKey = (kind: string, id: string) => {
    symbol(id);
    const key = kind + "/" + id;
    ensure(Object.hasOwn(inventory, key), "Choose an available " + kind + ".");
    return inventory[key];
  };
  function register(kind: "agent" | "trigger" | "workflow", id: string) {
    const name = symbol(id);
    const path = root + kind + "s/" + name + ".rs";
    ensure(
      !added.has(name) &&
        !Object.hasOwn(inventory, kind + "/" + id) &&
        !Object.values(inventory).includes(path),
      "A component already uses this ID or file. Choose a different " +
        kind +
        " ID.",
    );
    added.add(name);
    imports.push(`use super::${kind}s::${name}::${name};`);
    declarations.push(`${kind}(${name});`);
    return { name, path };
  }
  function agent(
    a: AgentInput,
    message?: { channel: string | string[]; workflow: string },
  ) {
    const { name, path } = register("agent", a.id);
    requireKey("model-choice", a.model);
    ensure(
      typeof a.name === "string" &&
        a.name.trim() &&
        a.name.length <= 80 &&
        !/[\u0000-\u001f]/.test(a.name),
      "Enter an agent name up to 80 characters.",
    );
    ensure(
      typeof a.instructions === "string" &&
        a.instructions.trim() &&
        new TextEncoder().encode(a.instructions).length <= 16000,
      "Enter instructions up to 16 KB.",
    );
    ensure(
      Array.isArray(a.tools) &&
        new Set(a.tools).size === a.tools.length &&
        a.tools.length <= 32,
      "Choose up to 32 distinct tools.",
    );
    const tools = a.tools.map((id) => {
      const tool = symbol(id);
      ensure(
        requireKey("tool", id) === root + "tools/" + tool + ".rs",
        "Choose a tool with its own SDK module.",
      );
      return `super::super::tools::${tool}::${tool}::attachment()`;
    });
    const prompt = `agents/prompts/${name}.md`;
    let chain = `.model_profile("${a.model}")`;
    if (tools.length)
      chain += `\n        .tools([\n            ${tools.join(",\n            ")},\n        ])`;
    if (message) {
      const ids = typeof message.channel === "string" ? [message.channel] : message.channel;
      symbol(message.workflow);
      chain += "\n        " + surfaceBinding(ids, inventory);
      chain += `\n        .on_message("${message.workflow}")`;
    }
    modules[path] = `use agent360_sdk::{LlmAgent, project_source};

#[agent360_sdk::agent(name = "${a.id}")]
pub(crate) fn ${name}() -> LlmAgent {
    LlmAgent::new(${JSON.stringify(a.name.trim())})
        .instructions(project_source!("${prompt}"))
        ${chain}
}
`;
    modules[root + prompt] = a.instructions.trimEnd() + "\n";
  }
  if (input.kind === "agent") agent(input.agent);
  else {
    ensure(
      input.kind === "route" &&
        ["webhook", "schedule", "message"].includes(input.trigger),
      "Select a trigger.",
    );
    const message = input.trigger === "message";
    const { workflow, destination } = input;
    ensure(
      !message || destination !== "existing",
      "Message routes need a new channel-bound agent.",
    );
    let target: string;
    if (destination === "existing") {
      const file = requireKey("workflow", workflow);
      const match =
        /^src\/agent360_src\/workflows\/([a-z][a-z0-9_]*)\.rs$/.exec(file);
      ensure(match, "The selected workflow needs a named SDK module.");
      target = symbol(match[1]);
    } else {
      const steps: StepInput[] | undefined =
        destination === "inline"
          ? [{ kind: "new-agent" }]
          : destination === "call"
            ? [{ kind: "agent", id: input.agentId }]
            : destination === "steps"
              ? input.steps
              : undefined;
      ensure(
        Array.isArray(steps) && steps.length > 0 && steps.length <= maxSteps,
        "Add between 1 and " + maxSteps + " steps to this workflow.",
      );
      const fresh = steps.filter((s) => s.kind === "new-agent").length;
      ensure(
        fresh <= 1,
        "Create one new agent per workflow. You can call registered agents multiple times.",
      );
      ensure(
        !message || fresh === 1,
        "Message routes need a new channel-bound agent.",
      );
      if (fresh)
        agent(
          input.agent,
          message ? { channel: input.channel, workflow } : undefined,
        );
      const { name, path } = register("workflow", workflow);
      target = name;
      const result = message ? "agent360_sdk::messaging::Reply" : "String";
      const placements: string[] = [];
      if (!message && steps[0].kind !== "field")
        placements.push(`agent360_sdk::map("event-text", |event: serde_json::Value| {
                Ok(event.to_string())
            })`);
      let calls = 0;
      for (const [i, step] of steps.entries()) {
        const position = i + 1;
        const label = "Step " + position + " — ";
        switch (step.kind) {
          case "agent":
          case "new-agent": {
            const id = step.kind === "agent" ? step.id : input.agent.id;
            if (step.kind === "agent") {
              ensure(!!id, label + "choose an agent.");
              requireKey("agent", id);
            }
            placements.push(
              ++calls === 1
                ? `ctx.call_agent::<String, String>("${id}")?`
                : `ctx.call_agent_at::<String, String>("call-agent-${position}", "${id}")?`,
            );
            break;
          }
          case "project": {
            ensure(!!step.id, label + "choose a compatible project step.");
            requireKey("step-definition", step.id);
            placements.push(`agent360_sdk::Callable::<String, String>::step("${step.id}")
                .as_step("project-step-${position}", agent360_sdk::Effect::Pure)`);
            break;
          }
          case "field": {
            ensure(
              !message && i === 0,
              label +
                "extract an event field only at the start of a schedule or webhook.",
            );
            ensure(
              typeof step.pointer === "string" &&
                step.pointer.length <= 256 &&
                /^\/(?:[^\x00-\x1f~\p{Cs}]|~[01])+$/u.test(step.pointer),
              label + "enter a JSON pointer such as /lead/name.",
            );
            placements.push(`agent360_sdk::map("event-field", |event: serde_json::Value| {
                let value = event.pointer(${JSON.stringify(step.pointer)})
                    .ok_or_else(|| agent360_sdk::Error("Event field is missing".into()))?;
                Ok(value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string()))
            })`);
            break;
          }
          case "format": {
            ensure(
              typeof step.template === "string" &&
                step.template.length <= 4096 &&
                !/[\x00-\x08\x0b\x0c\x0e-\x1f\p{Cs}]/u.test(step.template) &&
                step.template.split("{{input}}").length === 2,
              label + "include {{input}} once in the text template.",
            );
            placements.push(`agent360_sdk::map("format-${position}", |input: String| {
                Ok(${JSON.stringify(step.template)}.replace("{{input}}", &input))
            })`);
            break;
          }
          case "approval": {
            ensure(
              typeof step.reviewer === "string" &&
                /^[a-zA-Z0-9][a-zA-Z0-9._@-]{0,127}$/.test(step.reviewer),
              label + "enter the reviewer's principal ID.",
            );
            placements.push(`agent360_sdk::map("approval-${position}", |input: String| Ok(input))
                .review_if(true, "${step.reviewer}")`);
            break;
          }
          default:
            throw Error(label + "select a supported step.");
        }
      }
      if (message) placements.push('ctx.reply()?.text("reply")');
      modules[path] = `use agent360_sdk::{Workflow, WorkflowBuilder};

#[agent360_sdk::workflow(name = "${workflow}")]
pub(crate) fn ${name}() -> Workflow<${message ? "String" : "serde_json::Value"}, ${result}> {
    Workflow::deferred(|${calls ? "ctx" : "_ctx"}| {
        WorkflowBuilder::new("${workflow}")
            .version("1")
            .start(agent360_sdk::builtins::START)
${placements.map((p) => "            .then(" + p + ")").join("\n")}
            .max_steps(${Math.max(8, placements.length + 2)})
            .end(agent360_sdk::builtins::END)
    })
}
`;
      declarations.unshift("step(agent360_sdk::builtins::START);", "step(agent360_sdk::builtins::END);");
      if (calls)
        declarations.unshift("step(agent360_sdk::builtins::CALL_AGENT);");
      if (message) declarations.unshift("step(agent360_sdk::builtins::REPLY);");
    }
    if (!message) {
      const { name, path } = register("trigger", input.id);
      let definition =
        "builtins::WEBHOOK.verify(agent360_sdk::WebhookAccess::VerifiedCaller)";
      if (input.trigger === "schedule") {
        ensure(
          typeof input.time === "string" &&
            /^(?:[01]\d|2[0-3]):[0-5]\d$/.test(input.time),
          "Choose a daily time in UTC.",
        );
        const [h, m] = input.time.split(":").map(Number);
        definition = `builtins::CRON.schedule("0 ${m} ${h} * * *")`;
      }
      modules[path] = `use agent360_sdk::{WorkflowTrigger, builtins};

#[agent360_sdk::trigger(name = "${input.id}")]
pub(crate) fn ${name}() -> WorkflowTrigger {
    ${definition}
}
`;
      declarations.push(`triggered_workflow(${name} => ${target});`);
    }
  }
  return { imports, declarations, modules };
}

// Limit insertions to an unambiguous SDK project! and the first top-level
// inventory import. Preserve all other bytes, including custom Rust.
export function wire(before: string, plan: Additions) {
  const start = /^use super::[^;]+;[ \t]*\r?$/m.exec(before);
  const selections = [
    ...before.matchAll(
      /^([ \t]*).*\bagent360_sdk::project!\s*\{\s*(?:"[^"\n]+"|\w+);[ \t]*\r?$/gm,
    ),
  ];
  ensure(
    start && selections.length === 1 && start.index < selections[0].index!,
    "Expected one SDK project declaration and its imports. Review the wiring manually.",
  );
  const [match] = selections;
  const lines = plan.declarations.filter((line) => {
    const builtin = /::(START|END|CALL_AGENT|REPLY)\);/.exec(line);
    if (builtin)
      return !new RegExp(
        "step\\(\\s*(?:agent360_sdk::)?builtins::" + builtin[1] + "\\s*\\)",
      ).test(before);
    const route = / => (\w+)\);/.exec(line);
    if (route && !plan.declarations.includes("workflow(" + route[1] + ");"))
      ensure(
        before.includes("workflow(" + route[1] + ");"),
        "The destination uses a custom declaration. Review it manually.",
      );
    return true;
  });
  for (const imp of plan.imports) {
    const id = imp.split("::").at(-1)!.slice(0, -1);
    ensure(
      !new RegExp("\\b(?:agent|trigger|workflow)\\(\\s*" + id + "\\s*\\)").test(
        before,
      ),
      "That Rust name is already registered.",
    );
  }
  const eol = before.includes("\r\n") ? "\r\n" : "\n";
  const offset = match.index! + match[0].trimEnd().length;
  const pos = start.index + start[0].trimEnd().length;
  return (
    before.slice(0, pos) +
    eol +
    plan.imports.join(eol) +
    before.slice(pos, offset) +
    lines.map((l) => eol + match[1] + "    " + l).join("") +
    before.slice(offset)
  );
}
