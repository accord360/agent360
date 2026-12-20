export type Schema = Record<string, unknown>;
export const types = [
  "object",
  "string",
  "integer",
  "number",
  "boolean",
  "array",
  "null",
];
export const isObject = (v: unknown): v is Schema =>
  !!v && typeof v === "object" && !Array.isArray(v);
export const limits: Record<string, string[]> = {
  object: ["minProperties", "maxProperties"],
  string: ["minLength", "maxLength"],
  array: ["minItems", "maxItems"],
  number: ["minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum"],
  integer: ["minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum"],
};
const keywords = new Set([
  "type",
  "title",
  "description",
  "enum",
  "const",
  "properties",
  "required",
  "items",
  "additionalProperties",
  ...Object.values(limits).flat(),
]);
export function schemaIssue(value: unknown, local = false): string {
  if (value === null) return "";
  if (!isObject(value) || !value.type)
    return "Choose a root type or clear the schema.";
  if (new TextEncoder().encode(JSON.stringify(value)).length > 16384)
    return "Maximum schema size is 16 KiB.";
  function inspect(s: unknown, path: string, depth: number): string {
    if (depth > 12) return path + " exceeds 12 levels.";
    if (typeof s === "boolean") return "";
    if (!isObject(s)) return path + " must be a schema.";
    const fail = (why: string) => path + " · " + why;
    for (const k of Object.keys(s))
      if (
        !keywords.has(k) &&
        !(local && ["format", "default", "$schema", "examples"].includes(k))
      )
        return fail("Unsupported keyword " + k);
    if (s.type !== undefined) {
      const t = Array.isArray(s.type) ? s.type : [s.type];
      if (
        !t.length ||
        new Set(t).size !== t.length ||
        t.some((x) => typeof x !== "string" || !types.includes(x))
      )
        return fail("Invalid type.");
    }
    for (const k of ["description", "title"])
      if (k in s && typeof s[k] !== "string") return fail(k + " must be text.");
    if (
      "enum" in s &&
      (!Array.isArray(s.enum) ||
        !s.enum.length ||
        new Set(s.enum.map((x) => JSON.stringify(x))).size !== s.enum.length)
    )
      return fail("Enter distinct allowed values.");
    if (
      "required" in s &&
      (!Array.isArray(s.required) ||
        s.required.some((x) => typeof x !== "string") ||
        new Set(s.required).size !== s.required.length)
    )
      return fail("Required fields must be distinct names.");
    for (const k of Object.values(limits).flat())
      if (
        k in s &&
        (typeof s[k] !== "number" ||
          !Number.isFinite(s[k]) ||
          (/Length|Items|Properties/.test(k) &&
            (!Number.isSafeInteger(s[k]) || Number(s[k]) < 0)))
      )
        return fail(
          k +
            " must be a valid " +
            (/Length|Items|Properties/.test(k)
              ? "nonnegative integer."
              : "number."),
        );
    for (const suffix of ["Length", "Items", "Properties"])
      if (Number(s["min" + suffix]) > Number(s["max" + suffix]))
        return fail("Minimum exceeds maximum.");
    for (const low of ["minimum", "exclusiveMinimum"])
      for (const high of ["maximum", "exclusiveMaximum"])
        if (
          Number(s[low]) > Number(s[high]) ||
          (low in s &&
            s[low] === s[high] &&
            (low.startsWith("exclusive") || high.startsWith("exclusive")))
        )
          return fail("Numeric bounds leave no valid value.");
    if ("properties" in s) {
      if (!isObject(s.properties)) return fail("Expected named properties.");
      for (const [k, v] of Object.entries(s.properties)) {
        const e = inspect(v, path + "." + k, depth + 1);
        if (e) return e;
      }
    }
    for (const k of ["items", "additionalProperties"])
      if (k in s) {
        const e = inspect(s[k], path + "." + k, depth + 1);
        if (e) return e;
      }
    return "";
  }
  return inspect(value, "Schema", 0);
}
