import type { Item } from "./api";

export function stepIdentity(item: Item) {
  return item.definition
    ? JSON.stringify([item.origin, item.definition, item.version])
    : item.key;
}
export function usages(items: Item[], id: string) {
  const current = items.find((i) => i.kind === "step" && i.id === id);
  return current
    ? items.filter(
        (i) => i.kind === "step" && stepIdentity(i) === stepIdentity(current),
      )
    : [];
}
const descriptions: Record<string, string> = {
  "sdk.start": "Pass the workflow input to the first step",
  "sdk.end": "Return the workflow result",
  "sdk.conditional": "Follow the first matching condition",
  "sdk.switch": "Match a typed case or use Default",
  "sdk.iterator": "Process a list in input order",
  "sdk.collect": "Wait for all parallel results",
  "sdk.reply": "Continue the original DM or shared thread",
  "sdk.notify": "Start a new private conversation",
  "sdk.notify-group": "Start a private conversation per recipient",
};
export function stepLibrary(items: Item[]): Item[] {
  const definitions = new Map(
    items.flatMap((i) =>
      i.builtin
        ? [
            [
              i.key,
              {
                ...i,
                name: i.builtin.name,
                caption: [
                  descriptions[i.builtin.id] ?? i.builtin.audience,
                  ...new Set(
                    items
                      .filter(
                        (p) =>
                          p.kind === "step" &&
                          p.origin === "sdk" &&
                          p.definition === i.builtin?.id &&
                          p.version === i.builtin?.version,
                      )
                      .map((p) => JSON.parse(p.id)[0]),
                  ),
                ].join(" · "),
              },
            ] as const,
          ]
        : [],
    ),
  );

  const groups = new Map<string, Item[]>();
  for (const item of items) {
    if (
      item.kind !== "step" ||
      (item.origin === "sdk" &&
        items.some(
          (i) =>
            i.builtin?.id === item.definition &&
            i.builtin?.version === item.version,
        ))
    )
      continue;
    const key = stepIdentity(item);
    const registrations = groups.get(key) ?? [];
    registrations.push(item);
    groups.set(key, registrations);
  }
  const project = Array.from(groups.values(), (registrations) => {
    const item = registrations[0];
    const [, node] = JSON.parse(item.id);
    const flows = new Set(registrations.map((i) => JSON.parse(i.id)[0]));
    return {
      ...item,
      name: item.definition || node,
      caption: [item.version ? "v" + item.version : null, ...flows]
        .filter(Boolean)
        .join(" · "),
    };
  });
  return [...project, ...definitions.values()];
}
