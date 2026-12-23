import {
  Button,
  Checkbox,
  NativeSelect,
  NativeSelectOption,
  TextField,
  Textarea,
} from "@accord360/ui";
import { useState } from "react";
import {
  isObject,
  limits,
  schemaIssue,
  types,
  type Schema,
} from "../../schemaRules";
const pretty = (v: unknown) => (v == null ? "" : JSON.stringify(v, null, 2));
const labels: Record<string, string> = {
  minimum: "Minimum",
  maximum: "Maximum",
  exclusiveMinimum: "Greater than",
  exclusiveMaximum: "Less than",
  minLength: "Minimum length",
  maxLength: "Maximum length",
  minItems: "Minimum items",
  maxItems: "Maximum items",
  minProperties: "Minimum fields",
  maxProperties: "Maximum fields",
};
function Fields({
  schema,
  path,
  update,
  depth = 0,
}: {
  schema: unknown;
  path: string;
  update: (v: Schema | null) => void;
  depth?: number;
}) {
  const [name, rename] = useState(""),
    [error, fail] = useState("");
  if (depth > 12) return <p>Maximum depth reached.</p>;
  if (schema !== null && (!isObject(schema) || Array.isArray(schema.type)))
    return <p>Use JSON for this advanced constraint.</p>;
  const s = schema ?? {},
    type = String(s.type ?? "");
  const props = isObject(s.properties) ? s.properties : {},
    required = Array.isArray(s.required) ? s.required : [];
  function patch(k: string, v: unknown) {
    const next = { ...s };
    if (v === undefined) delete next[k];
    else next[k] = v;
    update(next);
  }
  function add() {
    const key = name.trim();
    if (!key || Object.hasOwn(props, key))
      return fail("Enter a unique field name.");
    patch("properties", { ...props, [key]: { type: "string" } });
    rename("");
    fail("");
  }
  return (
    <div className="schema-node">
      <div className="schema-row">
        <label>
          Type
          <NativeSelect
            aria-label={path + " type"}
            value={type}
            onChange={(e) => {
              const t = e.target.value;
              if (
                schema &&
                Object.keys(s).some(
                  (k) => !["title", "description", "type"].includes(k),
                ) &&
                !confirm(
                  "Replace this type and remove its existing fields and constraints?",
                )
              )
                return;
              if (!t) return update(null);
              const next: Schema = { type: t };
              for (const k of ["title", "description"])
                if (k in s) next[k] = s[k];
              if (t === "array") next.items = { type: "string" };
              update(next);
            }}
          >
            <NativeSelectOption value="" disabled={depth > 0}>
              {depth ? "Any" : "No additional constraint"}
            </NativeSelectOption>
            {types.map((t) => (
              <NativeSelectOption value={t} key={t}>
                {t}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
        {type && (
          <label>
            Description
            <TextField
              aria-label={path + " description"}
              value={String(s.description ?? "")}
              onChange={(e) =>
                patch("description", e.target.value || undefined)
              }
            />
          </label>
        )}
      </div>
      {type === "object" && (
        <>
          {Object.entries(props).map(([key, v]) => (
            <section className="schema-child" key={key}>
              <div className="schema-name">
                <strong>{key}</strong>
                <label>
                  <Checkbox
                    checked={required.includes(key)}
                    onCheckedChange={(b) =>
                      patch(
                        "required",
                        b
                          ? [...required, key]
                          : required.filter((k) => k !== key),
                      )
                    }
                  />
                  Required
                </label>
                <Button
                  size="sm"
                  variant="ghost"
                  aria-label={"Remove " + key}
                  onClick={() => {
                    const next = { ...props };
                    delete next[key];
                    update({
                      ...s,
                      properties: next,
                      required: required.filter((k) => k !== key),
                    });
                  }}
                >
                  Remove
                </Button>
              </div>
              <Fields
                schema={v}
                depth={depth + 1}
                path={path + "." + key}
                update={(child) =>
                  patch("properties", { ...props, [key]: child })
                }
              />
            </section>
          ))}
          {depth < 12 && (
            <div className="schema-name">
              <TextField
                placeholder="Field name"
                aria-label={path + " field name"}
                value={name}
                onChange={(e) => rename(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    add();
                  }
                }}
              />
              <Button size="sm" variant="secondary" onClick={add}>
                Add field
              </Button>
            </div>
          )}
          {error && <small role="alert">{error}</small>}
          {!isObject(s.additionalProperties) && (
            <label className="schema-check">
              <Checkbox
                checked={s.additionalProperties !== false}
                onCheckedChange={(b) =>
                  patch("additionalProperties", b === true)
                }
              />
              Allow additional fields
            </label>
          )}
        </>
      )}
      {type === "array" && (
        <section className="schema-child">
          <strong>Array items</strong>
          <Fields
            schema={s.items ?? {}}
            path={path + " items"}
            depth={depth + 1}
            update={(v) => patch("items", v)}
          />
        </section>
      )}
      {type && (
        <details>
          <summary>Validation rules</summary>
          <div className="schema-row">
            {(limits[type] ?? []).map((k) => (
              <label key={k}>
                {labels[k]}
                <TextField
                  type="number"
                  step={/Length|Items|Properties/.test(k) ? 1 : "any"}
                  value={String(s[k] ?? "")}
                  onChange={(e) =>
                    patch(
                      k,
                      e.target.value === ""
                        ? undefined
                        : Number(e.target.value),
                    )
                  }
                />
              </label>
            ))}
          </div>
          {["string", "boolean", "number", "integer"].includes(type) && (
            <Values key={type} schema={s} patch={patch} />
          )}
        </details>
      )}
    </div>
  );
}
function Values({
  schema: s,
  patch,
}: {
  schema: Schema;
  patch: (k: string, v: unknown) => void;
}) {
  const [value, set] = useState(""),
    [error, fail] = useState("");
  const values = Array.isArray(s.enum) ? s.enum : [];
  function apply(k: string) {
    const v =
      s.type === "string"
        ? value
        : s.type === "boolean"
          ? value === "true"
          : Number(value);
    if (
      s.type === "boolean"
        ? !["true", "false"].includes(value)
        : s.type !== "string" &&
          (!value.trim() ||
            !Number.isFinite(v) ||
            (s.type === "integer" && !Number.isInteger(v)))
    )
      return fail("Enter a valid " + s.type + " value.");
    if (k === "enum" && values.includes(v))
      return fail("Value already listed.");
    patch(k, k === "enum" ? [...values, v] : v);
    set("");
    fail("");
  }
  return (
    <>
      <div className="schema-name">
        <TextField
          aria-label="Constraint value"
          placeholder={"Enter " + s.type}
          value={value}
          onChange={(e) => set(e.target.value)}
        />
        <Button variant="secondary" size="sm" onClick={() => apply("enum")}>
          Add allowed value
        </Button>
        <Button variant="ghost" size="sm" onClick={() => apply("const")}>
          Set constant
        </Button>
      </div>
      {error && <small role="alert">{error}</small>}
      {values.map((v, i) => (
        <Button
          variant="secondary"
          size="sm"
          key={i}
          onClick={() =>
            patch(
              "enum",
              values.length === 1
                ? undefined
                : values.filter((_, n) => i !== n),
            )
          }
        >
          {JSON.stringify(v)} ×
        </Button>
      ))}
      {"const" in s && (
        <Button
          variant="secondary"
          size="sm"
          onClick={() => patch("const", undefined)}
        >
          Constant {JSON.stringify(s.const)} ×
        </Button>
      )}
    </>
  );
}
export function SchemaField({
  name,
  value,
  disabled,
  change,
  step = false,
  local = false,
}: {
  name: string;
  value: unknown;
  disabled: boolean;
  change: (v: unknown) => void;
  step?: boolean;
  local?: boolean;
}) {
  const [raw, toggle] = useState(false),
    [text, setText] = useState(() => pretty(value));
  const label = name === "input_schema" ? "Input schema" : "Output schema";
  const issue = schemaIssue(value, local);
  function parse(text: string) {
    setText(text);
    if (!text.trim()) return change(null);
    try {
      const v = JSON.parse(text);
      change(isObject(v) ? v : text);
    } catch {
      change(text);
    }
  }
  return (
    <section className="schema-field" aria-label={label}>
      <div className="schema-name">
        <strong>{label}</strong>
        {!disabled && (
          <>
            <Button
              size="sm"
              variant="ghost"
              aria-pressed={!raw}
              disabled={typeof value === "string"}
              onClick={() => toggle(false)}
            >
              Builder
            </Button>
            <Button
              size="sm"
              variant="ghost"
              aria-pressed={raw}
              onClick={() => toggle(true)}
            >
              JSON
            </Button>
          </>
        )}
      </div>
      {disabled ? (
        value != null ? (
          <pre>{pretty(value)}</pre>
        ) : (
          <small>
            {step || local
              ? "Registered contract only"
              : "Plain text · No JSON constraint"}
          </small>
        )
      ) : raw ? (
        <Textarea
          rows={8}
          spellCheck={false}
          aria-label={label + " JSON"}
          value={text}
          onChange={(e) => parse(e.target.value)}
        />
      ) : (
        <Fields
          schema={value ?? null}
          path={label}
          update={(next) => {
            setText(pretty(next));
            change(next);
          }}
        />
      )}
      {issue && <small role="alert">{issue}</small>}
    </section>
  );
}
