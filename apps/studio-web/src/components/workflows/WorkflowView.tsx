import { usages } from "../../stepLibrary";
import { lazy, Suspense } from "react";
import type { Entry } from "./Triggers";
import type { Item, Rights } from "../../api";
import { Button } from "@accord360/ui";
type GraphEntry = Omit<Entry, "kind"> & { kind: Entry["kind"] | "message" };
export type BoundaryStep = {
  id: string;
  definition: string;
  name: string;
};
export type Step = {
  boundary?: BoundaryStep & { position: "start" | "end" };
  reply?:boolean;
  effect?:string;
  builtin?: boolean;
  repeat_limit?: number | null;
  entry?: GraphEntry;
  id: string;
  key: string;
  targets: string[];
  edges: { to: string; label: string }[];
  iteration?: {
    items: {
      kind: "list" | "range";
      start?: number;
      end?: number;
      step?: number;
    };
    concurrency: number;
    collect_errors: boolean;
  } | null;
  mode: "for_each" | "next" | "end" | "route" | "parallel";
  join: string | null;
  approval: boolean;
};
export type Topology = {
  boundaries?: {
    start: BoundaryStep;
    end: BoundaryStep;
    entry: string | null;
    exits: string[];
  };
  entries?: GraphEntry[];
  start: string | null;
  nodes: Step[];
};
type Open = (key: string, step?: string) => void;
const Canvas = lazy(() => import("./WorkflowCanvas"));
export function WorkflowView({
  rights,
  refresh,
  graph,
  open,
}: {
  rights: Rights;
  refresh: () => Promise<void>;
  graph?: Topology | null;
  open: Open;
}) {
  if (!graph?.nodes.length)
    return (
      <p>No visible graph. Check the workflow references or server version.</p>
    );
  return (
    <Suspense fallback={<p>Loading graph…</p>}>
      <Canvas rights={rights} refresh={refresh} graph={graph} open={open} />
    </Suspense>
  );
}
export function StepUsage({
  id,
  items,
  open,
}: {
  id: string;
  items: Item[];
  open: Open;
}) {
  const matches = usages(items, id);
  return (
    <div className="usage">
      <h3>Where used</h3>
      {matches.map((step) => {
        const [flow, name] = JSON.parse(step.id);
        const key = "workflow/" + flow;
        return (
          <div key={step.key}>
            {items.some((i) => i.key === key) ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => open(key, name)}
              >
                {flow}
              </Button>
            ) : (
              flow
            )}
            {step.id === id ? (
              " · Current registration"
            ) : (
              <Button variant="ghost" size="sm" onClick={() => open(step.key)}>
                Inspect registration
              </Button>
            )}
          </div>
        );
      })}
      <small>
        Tests use the selected registration. Schemas apply across this
        definition version.
      </small>
    </div>
  );
}
