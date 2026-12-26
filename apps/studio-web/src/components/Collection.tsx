import { BuiltinIcon, BuiltinBadge } from "./workflows/BuiltinSteps";
import { NativeSelect, NativeSelectOption } from "@accord360/ui";
import { RegistryButton } from "@accord360/ui";
import { NewComponent } from "./NewComponent";
import { useState } from "react";
import { TextField } from "@accord360/ui";
import {
  Boxes,
  Bot,
  Brain,
  Workflow,
  Radio,
  Plug,
  Wrench,
  FileText,
  Route,
  Cpu,
  GitBranch,
  Zap,
  Bell,
  Send,
  Link,
  Search,
  X,
  LayoutGrid,
  List,
  ChevronRight,
  type LucideIcon,
} from "lucide-react";
import type { Item } from "../api";

const icons = new Map<string, LucideIcon>([
  ["agent", Bot],
  ["workflow", Workflow],
  ["tool", Wrench],
  ["prompt", FileText],
  ["surface", Radio],
  ["binding", Link],
  ["provider", Plug],
  ["memory", Brain],
  ["route", Route],
  ["agent-tool", Link],
  ["model", Cpu],
  ["trigger", Zap],
  ["step", GitBranch],
  ["notification", Bell],
  ["delivery", Send],
]);

export function KindIcon({
  kind,
  fallback = Boxes,
}: {
  kind: string;
  fallback?: LucideIcon;
}) {
  const Icon = icons.get(kind) ?? fallback;
  return (
    <span className="kind-icon" data-kind={kind}>
      <Icon size={18} />
    </span>
  );
}
export function label(id: string) {
  try {
    const parsed = JSON.parse(id);
    if (Array.isArray(parsed)) return parsed.filter(Boolean).join(" / ");
  } catch {}
  return id;
}

export function friendlyName(id: string) {
  return label(id)
    .split(/[-_ ]+/)
    .map((word) =>
      /^(gtm|hr|api|crm|usd)$/i.test(word)
        ? word.toUpperCase()
        : word.charAt(0).toUpperCase() + word.slice(1),
    )
    .join(" ");
}

type Props = {
  catalog: Item[];
  playground?: (key: string) => void;
  allowed: boolean;
  createTrigger?: () => void;
  title: string;
  icon: LucideIcon;
  items: Item[];
  preference: string;
  search: string;
  onSearch: (q: string) => void;
  href: (key: string) => string;
  select: (key: string) => void;
};
export function Collection({
  catalog,
  allowed,
  playground,
  createTrigger,
  title,
  icon: Icon,
  items,
  preference,
  search,
  onSearch,
  href,
  select,
}: Props) {
  const [grid, setGrid] = useState(() => {
    try {
      return localStorage.getItem(preference) === "grid";
    } catch {
      return false;
    }
  });
  function change(next: boolean) {
    setGrid(next);
    try {
      localStorage.setItem(preference, next ? "grid" : "list");
    } catch {
      /* Browser storage may be disabled. */
    }
  }
  function remember(key: string, value?: string) {
    try {
      if (value !== undefined) sessionStorage.setItem(preference + key, value);
      return sessionStorage.getItem(preference + key) ?? "";
    } catch {
      return "";
    }
  }
  const [filter, setFilter] = useState(() => remember(".filter")),
    [sort, setSort] = useState(() => remember(".sort"));
  function facet(i: Item) {
    if (i.kind === "agent") return i.internal ? "Internal" : "Surface-enabled";
    if (i.kind === "workflow")
      return catalog.some((r) => r.destination === i.key)
        ? "Triggered"
        : "No trigger";
    if (i.builtin) return "Built-in";
    if (i.kind === "step")
      return i.definition ? "Named definition" : "Workflow step";
    if (i.kind === "trigger" || i.kind === "route")
      return (
        (
          {
            message: "User message",
            webhook: "Webhook",
            cron: "Schedule",
          } as Record<string, string>
        )[
          i.triggerKind ??
            catalog.find((t) => t.key === i.trigger)?.triggerKind ??
            ""
        ] ?? "Other"
      );
    return (i.name ?? i.id).charAt(0).toUpperCase() < "N" ? "A–M" : "N–Z";
  }
  const facets = Array.from(new Set(items.map(facet))).sort();
  const active = facets.includes(filter) ? filter : "";
  const results = items.filter(
    (i) =>
      (!active || facet(i) === active) &&
      [
        label(i.id),
        i.name,
        i.caption,
        i.kind,
        i.builtin ? "Built-in" : "",
        i.builtin?.modes.includes("auto") ? "Stream Reply" : "",
      ]
        .join(" ")
        .toLowerCase()
        .includes(search.trim().toLowerCase().replace("qualification","qualif")),
  );
  const key = (i: Item) => (sort === "id" ? i.id : i.name || label(i.id));
  results.sort(
    (a, b) =>
      (sort === "desc" ? -1 : 1) *
      key(a).localeCompare(key(b), undefined, { numeric: true }),
  );
  const hint = "Search " + title.toLowerCase();
  return (
    <>
      <div className="collection-tools">
        <div className="search">
          <Search size={16} />
          <TextField
            aria-label={hint}
            placeholder={hint}
            value={search}
            onChange={(e) => onSearch(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onSearch("");
            }}
          />
          {search && (
            <RegistryButton
              variant="ghost"
              type="button"
              aria-label="Clear search"
              onClick={() => onSearch("")}
            >
              <X size={15} />
            </RegistryButton>
          )}
        </div>
        <NativeSelect
          aria-label="Filter"
          value={active}
          onChange={(e) => {
            remember(".filter", e.target.value);
            setFilter(e.target.value);
          }}
        >
          <NativeSelectOption value="">
            All {title.toLowerCase()}
          </NativeSelectOption>
          {facets.map((f) => (
            <NativeSelectOption key={f} value={f}>
              {f}
            </NativeSelectOption>
          ))}
        </NativeSelect>
        <NativeSelect
          aria-label="Sort"
          value={sort}
          onChange={(e) => {
            remember(".sort", e.target.value);
            setSort(e.target.value);
          }}
        >
          <NativeSelectOption value="">Name A–Z</NativeSelectOption>
          <NativeSelectOption value="desc">Name Z–A</NativeSelectOption>
          <NativeSelectOption value="id">Identifier</NativeSelectOption>
        </NativeSelect>
        <div className="layouts" role="group" aria-label="Collection view">
          <RegistryButton
            variant="ghost"
            type="button"
            title="List view"
            aria-label="List view"
            aria-pressed={!grid}
            onClick={() => change(false)}
          >
            <List size={18} />
          </RegistryButton>
          <RegistryButton
            variant="ghost"
            type="button"
            title="Grid view"
            aria-label="Grid view"
            aria-pressed={grid}
            onClick={() => change(true)}
          >
            <LayoutGrid size={17} />
          </RegistryButton>
        </div>
        {createTrigger && (
          <RegistryButton onClick={createTrigger}>
            Create new trigger
          </RegistryButton>
        )}
        {allowed && (
          <NewComponent
            title={title}
            items={catalog}
            preference={preference}
            query={search}
          />
        )}
      </div>

      <div className={grid ? "collection cards" : "collection rows"}>
        {results.map((i) => {
          return (
            <div className="collection-entry" key={i.key}>
              <a
                className="panel"
                href={href(i.key)}
                onClick={(e) => {
                  if (e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
                  e.preventDefault();
                  select(i.key);
                }}
              >
                {i.builtin ? (
                  <BuiltinIcon definition={i.builtin} />
                ) : (
                  <KindIcon kind={i.kind} fallback={Icon} />
                )}
                <span className="component-name">
                  {i.builtin ? (
                    <span className="step-name">
                      {i.name}
                      <BuiltinBadge />
                    </span>
                  ) : (
                    i.name || friendlyName(i.id)
                  )}
                  <small>{i.caption ?? label(i.kind)}</small>
                </span>
                <ChevronRight size={16} />
              </a>
              {playground && i.kind === "agent" && !i.internal && (
                <RegistryButton
                  size="sm"
                  variant="secondary"
                  aria-label={"Open playground for " + (i.name || i.id)}
                  onClick={() => playground(i.key)}
                >
                  Playground
                </RegistryButton>
              )}
            </div>
          );
        })}
      </div>
      {!results.length && (
        <div className="empty" aria-live="polite">
          <Search size={22} />
          <strong>
            {items.length
              ? "No matching components"
              : "No components available"}
          </strong>
          {search && (
            <RegistryButton variant="ghost" onClick={() => onSearch("")}>
              Clear filter
            </RegistryButton>
          )}
        </div>
      )}
    </>
  );
}
