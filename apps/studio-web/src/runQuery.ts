import type { Command } from "./api";

export const pageSize = 15;
export const statuses = [
  "queued", "running", "waiting_for_input", "waiting_for_approval",
  "paused", "succeeded", "failed", "cancelled",
];

// Only forward known, encoded filters. A malformed component scope must
// never turn into an unfiltered workspace request.
export function runQuery({ key, id, config, base = 0 }: Command) {
  const params = new URLSearchParams({
    limit: String(key === undefined ? 200 : pageSize),
    offset: String(Number.isSafeInteger(base) && base >= 0 ? base : 0),
  });
  if (key !== undefined) {
    const scope = /^(agent|workflow|route)\/(.+)$/.exec(key);
    if (!scope) throw Error("Invalid run scope.");
    params.set(scope[1], scope[2]);
    if (scope[1] === "route") {
      if (!id) throw Error("Missing destination workflow.");
      params.set("workflow", id);
    }
    if (scope[1] === "agent" && typeof config?.source === "string" && config.source.trim())
      params.set("source", config.source.trim());
    if (typeof config?.status === "string" && statuses.includes(config.status))
      params.set("status", config.status);
    if (typeof config?.id === "string" && config.id.trim())
      params.set("id", config.id.trim());
    if (typeof config?.since === "number" && Number.isSafeInteger(config.since) && config.since >= 0)
      params.set("since", String(config.since));
  }
  return params.toString();
}
