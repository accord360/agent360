type Row = {
  predicate?: string;
  value?: string | boolean | number;
  target: string;
};
export type Placement = {
  kind: "conditional" | "switch" | "iterator" | "collect";
  branches: Row[];
  otherwise: string;
  selector: string;
  scalar: "boolean" | "integer" | "string";
  cases: Row[];
  default: string;
  collection: string;
  limit: number;
  concurrency: number;
  body: string;
  join: string;
  retries: number;
};
export type Settings = {
  control: Placement;
  bounds: Placement;
  next: string[];
  keys?: string[];
};
const pointer = (s: string) =>
  typeof s === "string" &&
  (!s || s.startsWith("/")) &&
  !/~(?![01])|[\x00-\x1f\x7f]/.test(s) &&
  new TextEncoder().encode(s).length <= 256;
const within = (n: number, max: number, min = 1) =>
  Number.isSafeInteger(n) && n >= min && n <= max;
export function controlIssue(settings: unknown) {
  const { control: c, bounds: b, next } = settings as Settings;
  if (!c) return "";
  if (c.kind === "collect")
    return within(c.retries, b.retries, 0)
      ? ""
      : "Stay within the registered retry policy.";
  if (c.kind === "iterator")
    return pointer(c.collection) &&
      within(c.limit, b.limit) &&
      within(c.concurrency, b.concurrency) &&
      c.body === b.body &&
      c.join === b.join
      ? ""
      : "Check the collection pointer and registered limits.";
  const cond = c.kind === "conditional",
    rows = cond ? c.branches : c.cases;
  if (
    !rows?.length ||
    rows.length > 64 ||
    !next.includes(cond ? c.otherwise : c.default) ||
    rows.some((r) => !next.includes(r.target))
  )
    return "Choose a registered target for every branch and fallback.";
  if (cond)
    return rows.every((r) => pointer(r.predicate!))
      ? ""
      : "Use a JSON pointer for each predicate.";
  if (
    !pointer(c.selector) ||
    rows.some(
      ({ value: v }) =>
        (c.scalar === "integer"
          ? !Number.isSafeInteger(v)
          : typeof v !== c.scalar) ||
        new TextEncoder().encode(JSON.stringify(v)).length > 256,
    )
  )
    return "Check the selector and case types.";
  return new Set(rows.map((r) => r.value)).size === rows.length
    ? ""
    : "Use a different value for each case.";
}
export function ControlEditor({
  settings,
  disabled,
  change,
}: {
  settings: Settings;
  disabled: boolean;
  change: (v: Placement) => void;
}) {
  const { control: c, bounds: b, next, keys } = settings;
  const update = (patch: Partial<Placement>) => change({ ...c, ...patch });
  const issue = controlIssue(settings);
  const cond = c.kind === "conditional",
    rows = cond ? c.branches : c.cases;
  const replace = (list: Row[]) =>
    update(cond ? { branches: list } : { cases: list });
  const target = (label: string, value: string, set: (s: string) => void) => (
    <label>
      {label}
      <select value={value} onChange={(e) => set(e.target.value)}>
        {[...new Set(next)].map((s) => (
          <option key={s}>{s}</option>
        ))}
      </select>
    </label>
  );
  const number = (label: string, key: "retries" | "concurrency" | "limit") => (
    <label>
      {label} · maximum {b[key]}
      <input
        type="number"
        min={key === "retries" ? 0 : 1}
        max={b[key]}
        value={Number.isFinite(c[key]) ? c[key] : ""}
        onChange={(e) => update({ [key]: e.target.valueAsNumber })}
      />
    </label>
  );
  return (
    <fieldset className="control-placement" disabled={disabled}>
      <legend>
        {c.kind[0].toUpperCase() + c.kind.slice(1)} · This workflow only
      </legend>
      {c.kind === "collect" ? (
        <>
          <p>Wait for every branch. A failed branch stops delivery.</p>
          <strong>Result keys</strong>
          <ul>
            {keys?.map((k) => (
              <li key={k}>{k}</li>
            ))}
          </ul>
          {number("Pure step retries", "retries")}
        </>
      ) : c.kind === "iterator" ? (
        <>
          <label>
            Collection
            <input
              value={c.collection}
              onChange={(e) => update({ collection: e.target.value })}
            />
          </label>
          <p>
            Run {c.body} for each item, then send ordered results to {c.join}.
          </p>
          {number("Concurrent items", "concurrency")}
          {number("Item limit", "limit")}
        </>
      ) : (
        <>
          {!cond && (
            <label>
              Selector · {c.scalar}
              <input
                value={c.selector}
                onChange={(e) => update({ selector: e.target.value })}
              />
            </label>
          )}
          {rows.map((r, i) => {
            const name = cond ? (i ? "Else If " + i : "If") : "Case " + (i + 1);
            function patch(p: Partial<Row>) {
              replace(rows.map((v, j) => (i === j ? { ...v, ...p } : v)));
            }
            function move(offset: number) {
              const list = [...rows];
              list.splice(i, 1);
              list.splice(i + offset, 0, r);
              replace(list);
            }
            return (
              <section key={i}>
                <strong>{name}</strong>
                {!cond && c.scalar === "boolean" ? (
                  <label>
                    Value
                    <select
                      value={String(r.value)}
                      onChange={(e) =>
                        patch({ value: e.target.value === "true" })
                      }
                    >
                      <option>true</option>
                      <option>false</option>
                    </select>
                  </label>
                ) : (
                  <label>
                    {cond ? "Boolean predicate" : "Value"}
                    <input
                      type={!cond && c.scalar === "integer" ? "number" : "text"}
                      value={
                        cond
                          ? r.predicate
                          : typeof r.value === "number" && isNaN(r.value)
                            ? ""
                            : String(r.value)
                      }
                      onChange={(e) =>
                        patch(
                          cond
                            ? { predicate: e.target.value }
                            : {
                                value:
                                  c.scalar === "integer"
                                    ? e.target.valueAsNumber
                                    : e.target.value,
                              },
                        )
                      }
                    />
                  </label>
                )}
                {target("Go to", r.target, (target) => patch({ target }))}
                <div>
                  {[-1, 1].map((d) => (
                    <button
                      type="button"
                      aria-label={"Move " + name + (d < 0 ? " up" : " down")}
                      disabled={!rows[i + d]}
                      key={d}
                      onClick={() => move(d)}
                    >
                      {d < 0 ? "↑ Up" : "↓ Down"}
                    </button>
                  ))}
                  <button
                    type="button"
                    aria-label={"Remove " + name}
                    disabled={rows.length === 1}
                    onClick={() => replace(rows.filter((_, j) => j !== i))}
                  >
                    Remove
                  </button>
                </div>
              </section>
            );
          })}
          <button
            type="button"
            disabled={
              rows.length >= 64 ||
              (!cond && c.scalar === "boolean" && rows.length >= 2)
            }
            onClick={() =>
              replace([
                ...rows,
                cond
                  ? { predicate: "", target: next[0] }
                  : {
                      value:
                        c.scalar === "boolean"
                          ? !rows[0].value
                          : c.scalar === "integer"
                            ? 0
                            : "",
                      target: next[0],
                    },
              ])
            }
          >
            Add {cond ? "Else If" : "case"}
          </button>
          {cond
            ? target("Else", c.otherwise, (otherwise) => update({ otherwise }))
            : target("Default", c.default, (value) =>
                update({ default: value }),
              )}
        </>
      )}
      {c.kind !== "collect" && (
        <small>
          Use JSON pointers such as /status. A blank pointer selects the whole
          input.
        </small>
      )}
      {issue && <p role="alert">{issue}</p>}
    </fieldset>
  );
}
