import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { isAbsolute } from "node:path";
import type { SourceCommand, SourceResult } from "./sources";

type Session = {
  access: string;
  expires: number;
  version: number;
  host: string;
};
const sessions = new Map<string, Session>();
const verbs = new Set([
  "login",
  "list",
  "repositories",
  "refs",
  "projects",
  "open",
  "status",
  "refresh",
  "disconnect",
  "review",
]);
const errors = new Set([
  "invalid",
  "not_git",
  "missing_commit",
  "missing",
  "stale",
  "denied",
  "cancelled",
  "throttled",
  "unavailable",
  "limit",
  "unsupported",
]);

function exchange(
  s: Session,
  id: string,
  request: SourceCommand,
): Promise<SourceResult> {
  return new Promise((resolve) => {
    const env: NodeJS.ProcessEnv = { PATH: process.env.PATH };
    for (const [key, value] of Object.entries(process.env))
      if (/^AGENT360_SOURCE_(SECRET|CONFIG|PROVIDER_[A-Z0-9_]+)$/.test(key))
        env[key] = value;
    const p = spawn(s.host, ["sources", "rpc"], {
      env,
      stdio: ["pipe", "pipe", "ignore"],
      timeout: 27000,
      killSignal: "SIGKILL",
    });
    const fail = () => resolve({ error: "unavailable" });
    p.on("error", fail);
    p.stdin.on("error", fail);
    const chunks: Buffer[] = [];
    let total = 0;
    p.stdout.on("data", (chunk: Buffer) => {
      total += chunk.length;
      if (total > 1048577) {
        p.kill("SIGKILL");
        fail();
      } else chunks.push(chunk);
    });
    p.on("close", (code) => {
      if (code !== 0) return fail();
      try {
        const raw = JSON.parse(Buffer.concat(chunks).toString());
        if (raw.error)
          return resolve({
            error: errors.has(raw.error) ? raw.error : "unavailable",
          });
        const { view, projects, refs, repositories, installations, expires } =
          raw;
        resolve(
          JSON.parse(
            JSON.stringify({
              view,
              review: request.action === "review" ? raw.review : undefined,
              reviewTicket:
                view && raw.review_enabled === true ? raw.ticket : undefined,
              projects,
              refs,
              repositories,
              installations,
              expires,
            }),
          ),
        );
      } catch {
        fail();
      }
    });
    p.stdin.end(JSON.stringify({ access: s.access, session: id, request }));
  });
}

export async function invoke(
  cmd: SourceCommand,
  cookie?: string,
): Promise<{ data: SourceResult; session?: string }> {
  const host = process.env.AGENT360_SOURCE_HOST;
  if (!host || !isAbsolute(host)) return { data: { error: "disabled" } };
  if (
    !cmd ||
    !verbs.has(cmd.action) ||
    Buffer.byteLength(JSON.stringify(cmd)) >
      (cmd.action === "review" ? 516096 : 4096)
  )
    return { data: { error: "invalid" } };
  for (const [k, s] of sessions)
    if (s.expires <= Date.now()) sessions.delete(k);
  if (cmd.action === "login") {
    if (
      typeof cmd.access !== "string" ||
      cmd.access.length < 32 ||
      cmd.access.length > 1024 ||
      sessions.size >= 256
    )
      return { data: { error: "denied" } };
    const id = randomUUID();
    const s = {
      access: cmd.access,
      host,
      expires: Date.now() + 900000,
      version: 0,
    };
    const data = await exchange(s, id, { action: "list" });
    if (!data.installations) return { data };
    if (cookie) sessions.delete(cookie);
    sessions.set(id, s);
    return { data: { ...data, expires: s.expires }, session: id };
  }
  const s = cookie ? sessions.get(cookie) : undefined;
  if (!s || !cookie || s.host !== host) return { data: { error: "expired" } };
  const version = ++s.version;
  if (cmd.action === "disconnect") {
    sessions.delete(cookie);
    await exchange(s, cookie, cmd);
    return { data: {} };
  }
  const data = await exchange(s, cookie, cmd);
  if (
    sessions.get(cookie) !== s ||
    version !== s.version ||
    s.expires <= Date.now()
  )
    return { data: { error: "stale" } };
  if (data.error === "denied" && cmd.action !== "review") {
    sessions.delete(cookie);
    return { data: { error: "expired" } };
  }
  return {
    data: { ...data, expires: Math.min(s.expires, data.expires ?? s.expires) },
  };
}
