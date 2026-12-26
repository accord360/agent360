import { api } from "./index";
export type Schema =
  | {
      type?: string;
      properties?: Record<string, Schema>;
      required?: string[];
      items?: Schema;
    }
  | string
  | null;
export type Entry = {
  key: string;
  definition: {
    description: string;
    input: Schema;
    output: Schema;
    effects: string[];
    version: string;
    origin?: string;
  };
};
export type Use = {
  owner: { key: string };
  target: { key: string };
  placement: string;
  role: string;
};
export type Service = {
  key: string;
  kind: "app" | "server";
  name: string;
  personalSetup?: boolean;
  systemSetup?: boolean;
  provisioned?: boolean;
  operations?: string[];
  apps?: { name: string; operation: string; scopes: string[] }[];
};
export type Assignment = {
  key: string;
  service: string;
  operation: string;
  path: string[];
  resource: string;
  reasons: string[];
  required: string[];
  source: "inherited" | "override" | "shared" | "root" | "personal";
  slot?: string;
  eligible: string[];
  status: string;
  conditional: boolean;
};
export type Policy = {
  mode: "user" | { system: { principal: string } };
  roots: Record<string, string>;
  selections: {
    path: string[];
    target: string;
    choice: "parent" | "root" | { slot: string };
  }[];
  shared: Record<string, string>;
};
export type RouteInfo = {
  workflow: string;
  trigger: string;
  target: string | null;
  mode?: string;
  access?: Assignment[];
  policy?: Policy;
  revision?: string;
};
export type ServiceView = {
  services: Service[];
  routes: RouteInfo[];
  assign: boolean;
};
export type Impact = {
  revision: string;
  changes: { from: Assignment; to: Assignment }[];
};
export async function definitions<T extends Use | Entry>(key?: string) {
  let cursor: string | undefined;
  const rows: T[] = [];
  let snapshot: string | undefined, selected: Entry | undefined;
  do {
    const page: {
      items: T[];
      next?: string;
      selected?: Entry;
      snapshot: string;
    } = await api({ action: "definitions", key, config: { cursor } });
    if (snapshot && snapshot !== page.snapshot)
      throw Error("Project changed. Refresh to continue.");
    snapshot = page.snapshot;
    selected = page.selected;
    cursor = page.next;
    rows.push(...page.items);
    if (rows.length > 10000) throw Error("Please narrow this search.");
  } while (cursor);
  return { rows, selected, snapshot };
}
export function connections() {
  return api<ServiceView>({ action: "services" });
}
export function preview(route: RouteInfo, policy: Policy) {
  return api<Impact>({
    action: "service-preview",
    config: {
      trigger: route.trigger,
      target: route.target,
      workflow: route.workflow,
      revision: route.revision,
      proposed: policy,
    },
  });
}
export function choose(
  route: RouteInfo,
  account: Assignment,
  choice: string,
): Policy {
  if (!route.policy || !route.access?.some((a) => a.key === account.key))
    throw Error("Access cannot be changed");
  const next = structuredClone(route.policy);
  if (next.mode === "user") {
    if (choice === "personal") delete next.shared[account.key];
    else if (account.eligible.includes(choice))
      next.shared[account.key] = choice;
    else throw Error("Requires an approved shared assignment");
  } else {
    if (choice.startsWith("root/")) {
      const slot = choice.slice(5);
      if (!account.eligible.includes(slot))
        throw Error("Unavailable system account");
      next.roots[account.service] = slot;
      return next;
    }
    const same = (s: Policy["selections"][number]) =>
      s.target === account.service &&
      JSON.stringify(s.path) === JSON.stringify(account.path);
    next.selections = next.selections.filter((s) => !same(s));
    if (choice === "root")
      next.selections.push({
        target: account.service,
        path: account.path,
        choice: "root",
      });
    else if (account.eligible.includes(choice))
      next.selections.push({
        target: account.service,
        path: account.path,
        choice: { slot: choice },
      });
    else if (choice !== "parent")
      throw Error("Select an available system account");
  }
  return next;
}
export function typeName(schema: Schema): string {
  if (typeof schema === "string")
    return schema.includes("String")
      ? "Text"
      : (schema.split("::").at(-1) ?? "Defined in code");
  if (!schema) return "Defined in code";
  return schema.type === "array"
    ? "List of " + typeName(schema.items ?? null)
    : schema.type === "object"
      ? Object.keys(schema.properties ?? {}).join(", ") || "Record"
      : (schema.type ?? "Defined in code");
}
export function placementProblem(
  target: Entry,
  alias: string,
  mapping: string,
  output: string,
) {
  if (!/^[a-zA-Z][a-zA-Z0-9_-]{0,63}$/.test(alias))
    return "Choose a name that starts with a letter and has no spaces.";
  try {
    const fields = JSON.parse(mapping);
    if (
      !fields ||
      Array.isArray(fields) ||
      typeof fields !== "object" ||
      !Object.values(fields).every(
        (v) => typeof v === "string" && /^\$([.][a-zA-Z0-9_-]+)*$/.test(v),
      )
    )
      throw Error();
    const contract = target.definition.input;
    if (
      contract &&
      typeof contract === "object" &&
      contract.type === "object"
    ) {
      const missing = contract.required?.filter(
        (k) => !Object.hasOwn(fields, k),
      );
      if (missing?.length) return "Map required fields · " + missing.join(", ");
      if (
        Object.keys(fields).some(
          (k) => !Object.hasOwn(contract.properties ?? {}, k),
        )
      )
        return "Remove unrecognized input fields.";
    } else if (Object.keys(fields).length !== 1 || !fields.input)
      return "Map the input value.";
  } catch {
    return "Use an object mapping each input field to $ or $.field.";
  }
  if (output) {
    if (!target.key.startsWith("agent/"))
      return "This result is fixed by its definition.";
    try {
      const schema = JSON.parse(output);
      if (
        schema.type !== "object" ||
        !schema.properties ||
        typeof schema.properties !== "object" ||
        !Object.keys(schema.properties).length ||
        (schema.required !== undefined &&
          (!Array.isArray(schema.required) ||
            schema.required.some(
              (key: unknown) =>
                typeof key !== "string" ||
                !Object.hasOwn(schema.properties, key),
            ))) ||
        Array.isArray(schema.properties) ||
        !Object.values(schema.properties).every((v: any) =>
          ["string", "integer", "number", "boolean"].includes(v?.type),
        )
      )
        throw Error();
    } catch {
      return "Provide a flat object result with typed properties.";
    }
  }
  return "";
}
export function placementChoices(items: Entry[], owner: string, query: string) {
  return items.filter(
    (e) =>
      e.key !== owner &&
      /^(agent|function|workflow|tool|mcp-tool)\//.test(e.key) &&
      (e.key + " " + e.definition.description)
        .toLowerCase()
        .replaceAll(/[-_]/g, " ")
        .includes(
          query.trim().toLowerCase().replace("qualification", "qualif"),
        ),
  );
}
