export type WebhookPlan = {
  kind: "webhook";
  path: string;
  auth: "inherit" | "bearer" | "hmac" | "header";
  reference: string;
  header: string;
};
export type SchedulePlan = {
  kind: "cron";
  mode: "daily" | "weekly" | "monthly" | "interval" | "delay" | "cron";
  time: string;
  zone: string;
  day: string;
  amount: string;
  unit: "minutes" | "hours" | "days";
  first: "immediate" | "after" | "at";
  anchor: string;
  expression: string;
};
export type Plan = WebhookPlan | SchedulePlan;
export function initial(kind: Plan["kind"], value = ""): Plan {
  return kind === "webhook"
    ? { kind, path: value, auth: "inherit", reference: "", header: "X-API-Key" }
    : {
        kind,
        mode: value ? "cron" : "daily",
        time: "09:00",
        zone: "UTC",
        day: "1",
        amount: "1",
        unit: "hours",
        first: "after",
        anchor: "",
        expression: value || "0 0 9 * * *",
      };
}
function cron(value: string) {
  const tokens = value.trim().split(/\s+/);
  const bounds = [
    [0, 59],
    [0, 59],
    [0, 23],
    [1, 31],
    [1, 12],
    [1, 7],
  ];
  return (
    tokens.length === 6 &&
    tokens.every((token, i) => {
      const [min, max] = bounds[i];
      if (token === "*") return true;
      if (/^\*\/[1-9]\d?$/.test(token)) return Number(token.slice(2)) <= max;
      return (
        /^\d{1,2}$/.test(token) && Number(token) >= min && Number(token) <= max
      );
    })
  );
}
export function validate(p: Plan, occupied: string[] = []): string {
  if (p.kind === "webhook") {
    if (
      !/^\/[A-Za-z0-9_-]+(?:\/[A-Za-z0-9_-]+)*$/.test(p.path) ||
      p.path.length > 128
    )
      return "Use a relative path starting with / and no query, URL or credentials.";
    if (occupied.includes(p.path))
      return "This path is already registered or reserved by a local draft.";
    if (p.auth !== "inherit" && !/^env:[A-Z][A-Z0-9_]{1,62}$/.test(p.reference))
      return "Use a reference such as env:WEBHOOK_SECRET. Never enter a secret.";
    if (
      p.auth === "header" &&
      (!/^X-[A-Za-z0-9-]{1,60}$/i.test(p.header) ||
        /^x-forwarded-/i.test(p.header))
    )
      return "Choose a custom header such as X-API-Key.";
    return "";
  }
  if (p.mode === "cron")
    return cron(p.expression)
      ? ""
      : "Use six UTC fields with numbers, * or */n.";
  if (p.mode === "interval" || p.mode === "delay") {
    if (!/^[1-9]\d{0,4}$/.test(p.amount))
      return "Choose a positive whole number up to 99999.";
    if (p.mode === "delay" || p.first !== "at") return "";
    if (
      !/^\d{4}-\d\d-\d\dT\d\d:\d\d$/.test(p.anchor) ||
      !Number.isFinite(Date.parse(p.anchor + "Z")) ||
      new Date(p.anchor + "Z").toISOString().slice(0, 16) !== p.anchor
    )
      return "Choose a valid first date and time.";
  } else {
    if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(p.time))
      return "Choose a clock time.";
    if (
      p.mode !== "daily" &&
      (!/^[1-9]\d?$/.test(p.day) ||
        Number(p.day) > (p.mode === "weekly" ? 7 : 31))
    )
      return "Choose a valid day.";
  }
  try {
    if (!p.zone.trim()) return "Choose a time zone.";
    new Intl.DateTimeFormat("en", { timeZone: p.zone });
  } catch {
    return "Choose a valid IANA time zone.";
  }
  return "";
}
export function summary(p: Plan) {
  if (p.kind === "webhook") return p.path;
  switch (p.mode) {
    case "cron":
      return p.expression + " UTC";
    case "delay":
      return (
        "Wait " +
        p.amount +
        " " +
        p.unit +
        " after activation and each completion"
      );
    case "interval":
      return (
        "Every " +
        p.amount +
        " " +
        p.unit +
        " · first run " +
        (p.first === "at"
          ? p.anchor + " " + p.zone
          : p.first === "immediate"
            ? "at activation"
            : "after one interval")
      );
    default:
      return (
        (p.mode === "daily"
          ? "Daily"
          : p.mode === "weekly"
            ? [
                "",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
              ][Number(p.day)]
            : "Monthly on day " + p.day) +
        " at " +
        p.time +
        " " +
        p.zone
      );
  }
}

function supportedZones(): string[] {
  try {
    return Intl.supportedValuesOf("timeZone");
  } catch {
    return [];
  }
}

export function timeZoneOptions(current: string, supported = supportedZones()) {
  const zones = new Set(supported);
  if (current) zones.add(current);
  zones.delete("UTC");
  return {
    values: ["UTC", ...Array.from(zones).sort()],
    limited: supported.length === 0,
  };
}
