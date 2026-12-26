import type { Detail, Item } from "./api";

export function title(id: string) {
  return id
    .split(/[-_ ]+/)
    .map((part) =>
      /^(gtm|hr)$/i.test(part)
        ? part.toUpperCase()
        : part.charAt(0).toUpperCase() + part.slice(1),
    )
    .join(" ");
}

// Route references are authoritative. Never infer a destination from an agent,
// a workflow name, the order of the graph or a browser-local trigger draft.
export async function triggeredWorkflows(
  items: Item[],
  generation: number,
  read: (item: Item) => Promise<Detail>,
): Promise<Item[]> {
  const visible = new Map(items.map((i) => [i.key, i]));
  const routes = items.filter((i) => i.kind === "route");
  const triggers = new Map<string, Promise<Detail>>();
  async function current(i: Item) {
    const d = await read(i);
    if (d.generation !== generation) throw new Response(null, { status: 409 });
    return d.component;
  }
  async function project(route: Item): Promise<Item | undefined> {
    const references = route.references ?? (await current(route)).references;
    const trigger = visible.get(
      references.find((k) => k.startsWith("trigger/")) ?? "",
    );
    const workflow = visible.get(
      references.find((k) => k.startsWith("workflow/")) ?? "",
    );
    if (!trigger || !workflow) return;
    let type: unknown = trigger.triggerKind;
    if (!type) {
      if (!triggers.has(trigger.key)) triggers.set(trigger.key, read(trigger));
      const detail = await triggers.get(trigger.key)!;
      if (detail.generation !== generation)
        throw new Response(null, { status: 409 });
      type = detail.component.config.kind;
    }
    const agent = visible.get(
      references.find((k) => k.startsWith("agent/")) ?? "",
    );
    if (type === "message" && !agent) return;
    const kind =
      type === "message"
        ? "Internal message"
        : type === "cron"
          ? "Cron"
          : type === "webhook"
            ? "Webhook"
            : "Registered trigger";
    return {
      ...route,
      trigger: trigger.key,
      destination: workflow.key,
      name: title(trigger.id) + " → " + title(workflow.id),
      caption: [
        kind,
        agent?.name ?? agent?.id,
        title(trigger.id) + " → " + title(workflow.id),
      ]
        .filter(Boolean)
        .join(" · "),
    };
  }
  const result: Item[] = [];
  for (let i = 0; i < routes.length; i += 6) {
    const batch = await Promise.all(routes.slice(i, i + 6).map(project));
    for (const item of batch) if (item) result.push(item);
  }
  return result.sort((a, b) => a.name!.localeCompare(b.name!));
}

type Graph = NonNullable<Detail["graph"]>;

export function graphForTrigger(graph: Graph, trigger?: Item): Graph {
  if (!trigger) return { ...graph, entries: [] };
  const entry = graph.entries?.find((e) => e.name === trigger.id);
  return {
    ...graph,
    entries: [
      entry ?? {
        name: trigger.id,
        kind:
          trigger.triggerKind === "message" || trigger.triggerKind === "cron"
            ? trigger.triggerKind
            : "webhook",
        url: trigger.url,
        auth: trigger.auth,
      },
    ],
  };
}
