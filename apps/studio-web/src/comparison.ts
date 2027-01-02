import type { Config } from "./api";

// JSON objects compare by key, arrays by position. Missing is distinct from null.
function canonical(value: unknown): string {
  return JSON.stringify(value, (_, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(
          Object.keys(item)
            .sort()
            .map((key) => [key, item[key]]),
        )
      : item,
  );
}

export function compareFields(
  from: Record<string, Config>,
  to: Record<string, Config>,
  complete = true,
) {
  return Array.from(
    new Set([...Object.keys(from), ...Object.keys(to)]),
  ).flatMap((key) => {
    const left = Object.hasOwn(from, key) ? from[key] : {};
    const right = Object.hasOwn(to, key) ? to[key] : {};
    return Array.from(
      new Set([...Object.keys(left), ...Object.keys(right)]),
    ).flatMap((field) => {
      const before = Object.hasOwn(left, field) ? left[field] : undefined;
      const after = Object.hasOwn(right, field) ? right[field] : undefined;
      if (!complete && (before === undefined || after === undefined)) return [];
      const change =
        before === undefined
          ? "Added"
          : after === undefined
            ? "Removed"
            : canonical(before) !== canonical(after)
              ? "Changed"
              : "";
      return [{ key, field, before, after, change }];
    });
  });
}
