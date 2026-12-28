import {
  active,
  binding,
  begin,
  cancelAttempt,
  githubApproval,
  localApproval,
  methods,
  type GitHubGrant,
} from "./sourceAuth.server";
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { isAbsolute } from "node:path";
import type { SourceCommand, SourceResult } from "../../src/api/sources";

type Session = {
  access: string;
  github?: GitHubGrant;
  instances?: Set<string>;
  scope?: string;
  expires: number;
  version: number;
  host: string;
};
const sessions = new Map<string, Session>();
const verbs = new Set([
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
    if (s.github) {
      env.AGENT360_SOURCE_CONFIG = s.github.config;
      env.AGENT360_SOURCE_SECRET = s.access;
      env.AGENT360_GITHUB_USER_ID = s.github.user;
      env.AGENT360_GITHUB_TENANT = s.github.tenant;
      env.AGENT360_GITHUB_USER_TOKEN = s.github.token;
    } else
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

type Result = { data: SourceResult; session?: string; attempt?: string };
function prune() {
  for (const [key, s] of sessions)
    if (s.expires <= Date.now()) sessions.delete(key);
}

// This entry point is server-only. The browser may only complete a bound attempt.
export async function establish(
  access: string,
  previous?: string,
  github?: GitHubGrant,
  valid = () => true,
  scope: "local" | "github" | "external" = github ? "github" : "local",
): Promise<Result> {
  prune();
  const host = github?.host ?? process.env.AGENT360_SOURCE_HOST;
  if (
    !host ||
    !isAbsolute(host) ||
    access.length < 32 ||
    access.length > 1024 ||
    sessions.size >= 256
  )
    return { data: { error: "denied" } };
  const id = randomUUID();
  const s: Session = {
    access,
    host,
    github,
    expires: Math.min(Date.now() + 900000, github?.expires ?? Infinity),
    version: 0,
  };
  const data = await exchange(s, id, { action: "list" });
  if (!data.installations)
    return {
      data: { error: github ? "no_github" : (data.error ?? "unavailable") },
    };
  if (scope !== "external") {
    data.installations = data.installations.filter((i) =>
      github
        ? i.provider.key === "github" && !i.provider.local
        : i.provider.key !== "github",
    );
    if (!data.installations.length)
      return { data: { error: github ? "no_github" : "no_local" } };
    s.scope = binding(github ? "github" : "local");
    s.instances = new Set(data.installations.map((i) => i.instance));
  }
  if (!valid() || s.expires <= Date.now() || (scope !== "external" && !s.scope))
    return { data: { error: "stale" } };
  if (previous) sessions.delete(previous);
  sessions.set(id, s);
  return { data: { ...data, expires: s.expires }, session: id };
}

export async function completeGitHub(
  id: string,
  url: URL,
  request: typeof fetch = fetch,
): Promise<Result> {
  const result = await githubApproval(id, url, request);
  if ("error" in result) return { data: { error: result.error } };
  const { attempt, grant } = result;
  try {
    return await establish(randomUUID(), attempt.previous, grant, () =>
      active(id, attempt),
    );
  } finally {
    cancelAttempt(id);
  }
}
export async function sourceAction(
  cmd: SourceCommand,
  cookie?: string,
  pending = "",
): Promise<Result> {
  if (!cmd) return { data: { error: "invalid" } };
  switch (cmd.action) {
    case "options": {
      const existing =
        cookie && sessions.has(cookie)
          ? await invoke({ action: "list" }, cookie)
          : undefined;
      return {
        data: {
          methods: methods(),
          installations: existing?.data.installations,
          expires: existing?.data.expires,
        },
      };
    }
    case "github":
    case "local":
      return begin(cmd.action, cookie, pending);
    case "cancel":
      cancelAttempt(pending);
      return { data: {} };
    case "approve": {
      const a = localApproval(pending);
      if (!a)
        return {
          data: { error: a === false ? "waiting" : "approval_expired" },
        };
      try {
        const access =
          process.env.AGENT360_SOURCE_HOST === "/usr/local/bin/source-proxy"
            ? randomUUID()
            : (process.env.AGENT360_SOURCE_SECRET ?? "");
        return await establish(access, a.previous, undefined, () =>
          active(pending, a),
        );
      } finally {
        cancelAttempt(pending);
      }
    }
    case "disconnect":
      cancelAttempt(pending);
      break;
  }
  return invoke(cmd, cookie);
}

export async function invoke(
  cmd: SourceCommand,
  cookie?: string,
): Promise<Result> {
  if (
    !cmd ||
    !verbs.has(cmd.action) ||
    Buffer.byteLength(JSON.stringify(cmd)) >
      (cmd.action === "review" ? 516096 : 4096)
  )
    return { data: { error: "invalid" } };
  prune();
  const s = cookie ? sessions.get(cookie) : undefined;
  if (cookie && !s) return { data: { error: "expired" } };
  const host = s?.github
    ? process.env.AGENT360_GITHUB_HOST
    : process.env.AGENT360_SOURCE_HOST;
  if (s?.scope && s.scope !== binding(s.github ? "github" : "local")) {
    sessions.delete(cookie!);
    return { data: { error: "expired" } };
  }
  if (!host || !isAbsolute(host)) return { data: { error: "disabled" } };
  if (!s || !cookie || s.host !== host) return { data: { error: "expired" } };
  const version = ++s.version;
  if (cmd.action === "disconnect") {
    sessions.delete(cookie);
    await exchange(s, cookie, cmd);
    return { data: {} };
  }
  const instance =
    "target" in cmd
      ? cmd.target?.instance
      : "instance" in cmd
        ? cmd.instance
        : undefined;
  if (instance !== undefined && s.instances && !s.instances.has(instance))
    return { data: { error: "denied" } };
  if (s.github && cmd.action === "review") return { data: { error: "denied" } };
  const data = await exchange(s, cookie, cmd);
  if (
    sessions.get(cookie) !== s ||
    version !== s.version ||
    s.expires <= Date.now()
  )
    return { data: { error: "stale" } };
  if (data.installations && s.instances) {
    data.installations = data.installations.filter(
      (i) =>
        s.instances!.has(i.instance) &&
        (s.github ? i.provider.key === "github" : i.provider.key !== "github"),
    );
    if (!data.installations.length) data.error = "denied";
  }
  if (
    data.view &&
    s.instances &&
    !s.instances.has(data.view.binding.identity.instance)
  )
    data.error = "denied";
  if (data.error === "denied" && cmd.action !== "review") {
    sessions.delete(cookie);
    return { data: { error: "expired" } };
  }
  if (data.expires) s.expires = Math.min(s.expires, data.expires);
  if (s.expires <= Date.now()) {
    sessions.delete(cookie);
    return { data: { error: "expired" } };
  }
  return { data: { ...data, expires: s.expires } };
}
