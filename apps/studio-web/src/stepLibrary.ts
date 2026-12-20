import type { Item } from "./api";

function identity(item: Item) {
  return item.definition
    ? JSON.stringify([item.definition, item.version])
    : item.key;
}
export function usages(items: Item[], id: string) {
  const current = items.find((i) => i.kind === "step" && i.id === id);
  return current
    ? items.filter(
        (i) => i.kind === "step" && identity(i) === identity(current),
      )
    : [];
}
export function stepLibrary(items: Item[]) {
  const groups = new Map<string, Item[]>();
  for (const item of items) {
    if (item.kind !== "step") continue;
    const key = identity(item);
    const registrations = groups.get(key) ?? [];
    registrations.push(item);
    groups.set(key, registrations);
  }
  return Array.from(groups.values(), (registrations) => {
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
}
