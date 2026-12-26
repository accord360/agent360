import { useRef, useState } from "react";
import { Link } from "@tanstack/react-router";
import {
  RegistryButton as Button,
  TextField,
  Textarea,
  NativeSelect,
  NativeSelectOption,
} from "@accord360/ui";
import { ChevronRight, Plus, Network } from "lucide-react";
import {
  definitions,
  type Entry,
  type Use,
  typeName,
  placementProblem,
  placementChoices,
} from "../../api/composition";
import { category, useSession } from "../Studio";
import { sections } from "../../navigation";
import { title, useRead } from "./Access";

async function relationships(key: string) {
  const base = await definitions<Use>(key);
  const incoming = base.rows.filter((u) => u.target.key === key);
  const outgoing = base.rows.filter((u) => u.owner.key === key);
  const links = Array.from(
    new Set([
      ...incoming
        .filter((u) => u.owner.key.startsWith("tool/"))
        .map((u) => u.owner.key),
      ...outgoing.filter((u) => u.role === "route").map((u) => u.target.key),
    ]),
  );
  const related = new Map<string, Use[]>();
  for (const k of links) {
    const page = await definitions<Use>(k);
    if (page.snapshot !== base.snapshot) throw Error();
    related.set(
      k,
      page.rows.filter((u) => u.target.key === k),
    );
  }
  return { ...base, incoming, outgoing, related };
}
function PlacementLink({
  edge,
  reverse = false,
}: {
  edge: Use;
  reverse?: boolean;
}) {
  const { components } = useSession().editor;
  const k =
    edge.role === "route"
      ? edge.placement
      : reverse
        ? edge.owner.key
        : edge.target.key;
  const item = components.find((i) => i.key === k);
  const group = category(k);
  const name = item?.name ?? title(k);
  const content = (
    <span>
      {name}
      <small>
        {edge.role === "route"
          ? "Message route"
          : title(edge.role) + " · " + title(edge.placement)}
      </small>
    </span>
  );
  if (item && group >= 0)
    return (
      <Link
        to={sections[group]}
        search={{
          component: k,
          tab: edge.role === "route" ? "access" : "references",
        }}
        className="compose-tile"
      >
        {content}
        <ChevronRight />
      </Link>
    );
  if (k.startsWith("mcp-server/"))
    return (
      <Link
        to="/mcp-servers"
        search={{ component: k }}
        className="compose-tile"
      >
        {content}
        <ChevronRight />
      </Link>
    );
  return <div className="compose-tile">{content}</div>;
}
const identity = (u: Use) =>
  JSON.stringify([u.owner.key, u.placement, u.target.key, u.role]);
function Contract({ entry }: { entry: Entry }) {
  const d = entry.definition;
  return (
    <div className="compose-need">
      <strong>{title(entry.key)}</strong>
      {d.description !== entry.key.split("/")[1]?.replaceAll(/[-_]/g, " ") && (
        <p>{d.description}</p>
      )}
      <p>
        Input · {typeName(d.input)}
        <br />
        Result · {typeName(d.output)}
      </p>
      <p>
        {d.origin === "sdk" ? "Selected from SDK" : "Project selection"} ·{" "}
        {d.effects?.length
          ? d.effects.join(", ")
          : "Permissions checked at each use"}
      </p>
    </div>
  );
}
export function Composition() {
  const {
    editor: { app, rights, selected, visitTab },
    dashboard: { refreshId },
  } = useSession();
  const scope = JSON.stringify([app, rights, selected, refreshId]);
  const { data, state } = useRead(() => relationships(selected), scope);
  if (!data?.selected) return state;
  const owner =
    selected.startsWith("agent/") || selected.startsWith("workflow/");
  return (
    <div className="compose">
      <Contract entry={data.selected} />
      <h3>
        <Network size={17} /> Where used
      </h3>
      <p>
        Changing this definition can affect every use. Changing one placement
        affects only that caller.
      </p>
      {!data.incoming.length && <p>No visible consumers.</p>}
      {data.incoming.map((u) => (
        <div key={identity(u)} className="compose-grid">
          <PlacementLink edge={u} reverse />
          {data.related.get(u.owner.key)?.map((v) => (
            <PlacementLink key={identity(v)} edge={v} reverse />
          ))}
        </div>
      ))}
      {data.outgoing.length > 0 && (
        <>
          <h3>Uses</h3>
          <div className="compose-grid">
            {data.outgoing
              .filter((u) => u.role !== "route")
              .map((u) => (
                <PlacementLink key={identity(u)} edge={u} />
              ))}
          </div>
        </>
      )}
      {[...data.related]
        .filter(([k]) => k.startsWith("trigger-preset/"))
        .map(([k, uses]) => (
          <section key={k}>
            <h3>Channel event · {title(k)}</h3>
            <div className="compose-grid">
              {uses.map((u) => (
                <PlacementLink key={identity(u)} edge={u} />
              ))}
            </div>
          </section>
        ))}
      <div className="compose-actions">
        {owner && (
          <Picker
            key={scope}
            owner={selected}
            snapshot={data.snapshot!}
            used={data.outgoing}
          />
        )}
        {rights.edit &&
          (rights.source_sync || rights.checkout?.paths[selected]) && (
            <Button variant="outline" onClick={() => visitTab("Source")}>
              Review shared source
            </Button>
          )}
        {rights.traces && (
          <Link to="/runs" search={{ q: selected.split("/").at(-1) }}>
            Inspect executions
          </Link>
        )}
        {selected.startsWith("workflow/") && (
          <Button variant="outline" onClick={() => visitTab("Access")}>
            Check access
          </Button>
        )}
      </div>
    </div>
  );
}
function Picker({
  owner,
  snapshot,
  used,
}: {
  owner: string;
  snapshot: string;
  used: Use[];
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [open, set] = useState(false);
  const tool = owner.startsWith("agent/");
  const name = tool ? "tool" : "step";
  return (
    <>
      <Button
        onClick={() => {
          set(true);
          ref.current?.showModal();
        }}
      >
        <Plus size={15} />
        Choose a {name}
      </Button>
      <dialog
        ref={ref}
        aria-labelledby="placement-title"
        className="compose-dialog"
        onClose={() => set(false)}
      >
        <h2 id="placement-title">Use as a {name}</h2>
        {open && (
          <Choices
            owner={owner}
            snapshot={snapshot}
            used={used}
            close={() => ref.current?.close()}
          />
        )}
        <footer>
          <Button variant="outline" onClick={() => ref.current?.close()}>
            Close
          </Button>
        </footer>
      </dialog>
    </>
  );
}
function Choices({
  owner,
  snapshot,
  used,
  close,
}: {
  owner: string;
  snapshot: string;
  used: Use[];
  close: () => void;
}) {
  const { rights, visitTab } = useSession().editor;
  const [q, search] = useState("");
  const [key, select] = useState("");
  const { data, state } = useRead(() => definitions<Entry>(), owner);
  if (!data) return state;
  if (data.snapshot !== snapshot)
    return <p role="alert">The project changed. Refresh before editing.</p>;
  const entries = placementChoices(data.rows, owner, q);
  const entry = entries.find((e) => e.key === key);
  if (entry)
    return (
      <>
        <Button variant="ghost" onClick={() => select("")}>
          ← Choose another
        </Button>
        <Contract entry={entry} />
        {rights.edit && rights.preview ? (
          <Prepare
            entry={entry}
            snapshot={snapshot}
            used={used}
            owner={owner}
            review={
              rights.source_sync || rights.checkout?.paths[owner]
                ? () => {
                    close();
                    visitTab("Source");
                  }
                : undefined
            }
          />
        ) : (
          <p>Placement editing needs edit and preview permissions.</p>
        )}
      </>
    );
  return (
    <>
      <TextField
        autoFocus
        type="search"
        aria-label="Search reusable logic"
        placeholder="Search tools, workflows and agents"
        value={q}
        onChange={(e) => search(e.target.value)}
      />
      <div className="compose-grid">
        {entries.map((e) => (
          <button
            className="compose-tile"
            key={e.key}
            onClick={() => select(e.key)}
          >
            <span>
              {title(e.key)}
              <small>
                {title(e.key.split("/")[0])} · {e.definition.description}
              </small>
            </span>
            <ChevronRight />
          </button>
        ))}
      </div>
      {!entries.length && <p>No eligible matches for this placement.</p>}
    </>
  );
}
function Prepare({
  entry,
  owner,
  snapshot,
  used,
  review,
}: {
  entry: Entry;
  owner: string;
  snapshot: string;
  used: Use[];
  review?: () => void;
}) {
  const existing = used.filter((u) => u.target.key === entry.key);
  const [prior, edit] = useState("");
  const [alias, rename] = useState(
    entry.key.split("/").at(-1)!.replaceAll(".", "_"),
  );
  const [description, describe] = useState(entry.definition.description);
  const [form, format] = useState("text");
  const [output, request] = useState("");
  const [permission, narrow] = useState("review");
  const schema = entry.definition.input;
  const fields =
    typeof schema === "object" && schema?.type === "object"
      ? Object.keys(schema.properties ?? {})
      : [];
  const [mapping, map] = useState(
    JSON.stringify(
      fields.length
        ? Object.fromEntries(fields.map((k) => [k, "$." + k]))
        : { input: "$" },
      null,
      2,
    ),
  );
  const [state, set] = useState<"preview" | "busy" | "failed">();
  const agent = entry.key.startsWith("agent/");
  const error =
    placementProblem(entry, alias, mapping, output) ||
    (!description.trim()
      ? "Describe this use."
      : used.some(
            (u) =>
              u.placement === alias &&
              (alias !== prior || u.target.key !== entry.key),
          )
        ? "This caller already has a placement with that name."
        : "");
  async function check() {
    set("busy");
    try {
      const current = await definitions<Use>(entry.key);
      if (
        current.snapshot !== snapshot ||
        current.selected?.definition.version !== entry.definition.version
      )
        throw Error();
      set("preview");
    } catch {
      set("failed");
    }
  }
  return (
    <fieldset
      disabled={state === "busy"}
      style={{ border: 0, padding: 0, minWidth: 0, margin: 0 }}
      onChange={() => set(undefined)}
    >
      {existing.length > 0 && (
        <label>
          Placement to edit
          <NativeSelect
            value={prior}
            onChange={(e) => {
              const name = e.target.value;
              edit(name);
              rename(name || entry.key.split("/").at(-1)!.replaceAll(".", "_"));
            }}
          >
            <NativeSelectOption value="">New placement</NativeSelectOption>
            {existing.map((u) => (
              <NativeSelectOption key={identity(u)} value={u.placement}>
                {title(u.placement)}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
      )}
      {prior && (
        <p>
          Replacing {title(prior)} in {title(owner)}. The proposed mapping
          starts with matching fields. Verify any custom mapping in source
          before review.
        </p>
      )}
      <label>
        Placement name
        <TextField value={alias} onChange={(e) => rename(e.target.value)} />
      </label>
      <label>
        Purpose
        <TextField
          value={description}
          onChange={(e) => describe(e.target.value)}
        />
      </label>
      {agent && (
        <label>
          Input form
          <NativeSelect value={form} onChange={(e) => format(e.target.value)}>
            {["text", "messages", "structured"].map((v) => (
              <NativeSelectOption key={v} value={v}>
                {title(v)}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
      )}
      <label>
        Input mapping
        <Textarea value={mapping} onChange={(e) => map(e.target.value)} />
      </label>
      {agent && (
        <label>
          Requested result schema · leave empty for text
          <Textarea value={output} onChange={(e) => request(e.target.value)} />
        </label>
      )}
      <label>
        Permissions
        <NativeSelect
          value={permission}
          onChange={(e) => narrow(e.target.value)}
        >
          <NativeSelectOption value="review">
            Require review before use
          </NativeSelectOption>
          <NativeSelectOption value="disabled">
            Keep disabled
          </NativeSelectOption>
        </NativeSelect>
      </label>
      {error && <p role="alert">{error}</p>}
      <Button disabled={!!error || state === "busy"} onClick={check}>
        Preview placement
      </Button>
      {state === "failed" && (
        <p role="alert">Access or definition changed. Refresh to retry.</p>
      )}
      {state === "preview" && (
        <div
          tabIndex={-1}
          ref={(node) => {
            if (node) node.focus();
          }}
          role="status"
          className="compose-need"
        >
          <strong>
            {title(owner)} → {title(alias)}
          </strong>
          <p>
            Before · {prior ? title(prior) : "Unassigned"}. Proposed · Only this
            placement changes. The shared definition and other callers stay
            unchanged.
          </p>
          <p>
            Locked result ·{" "}
            {output
              ? typeName(JSON.parse(output))
              : agent
                ? "Text"
                : typeName(entry.definition.output)}{" "}
            · {permission === "review" ? "Review required" : "Disabled"}
          </p>
          <details>
            <summary>Proposed mapping</summary>
            <pre>
              {JSON.stringify(
                {
                  alias,
                  description,
                  form: agent ? form : undefined,
                  fields: JSON.parse(mapping),
                  result: output ? JSON.parse(output) : undefined,
                  permission,
                },
                null,
                2,
              )}
            </pre>
          </details>
          <p>
            Untested design preview. No grants or source edits. Implement the
            mapping in the caller’s source and review its diff. Playground
            cannot test new bindings.
          </p>
          {output && (
            <p>
              Structured results require a compatible model. Verify capability
              at build and activation.
            </p>
          )}
          {review && <Button onClick={review}>Open caller source</Button>}
        </div>
      )}
    </fieldset>
  );
}
