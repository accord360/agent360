// Source authorization is independent of the harness session. Neither bearer
// credentials nor the PKCE verifier cross the browser boundary.
import { randomBytes, createHash, randomUUID } from "node:crypto";
import { isAbsolute, join } from "node:path";
import { statSync, unlinkSync } from "node:fs";

export const origin = () =>
  process.env.STUDIO_ORIGIN || "http://127.0.0.1:3612";
export const callbackPath = "/auth/github/callback";
export type GitHubGrant = {
  user: string;
  token: string;
  tenant: string;
  config: string;
  host: string;
  expires: number;
};
const random = () => randomBytes(32).toString("base64url");
function githubConfig() {
  const {
    AGENT360_GITHUB_CLIENT_ID: client,
    AGENT360_GITHUB_CLIENT_SECRET: secret,
    AGENT360_GITHUB_HOST: host,
    AGENT360_GITHUB_CONFIG_DIR: dir,
    AGENT360_GITHUB_TENANT: tenant,
  } = process.env;
  if (
    !client ||
    !secret ||
    !tenant ||
    !dir ||
    !host ||
    !isAbsolute(dir) ||
    !isAbsolute(host)
  )
    return;
  const base = new URL(origin());
  if (
    base.origin !== origin() ||
    (base.protocol !== "https:" &&
      !["localhost", "127.0.0.1", "[::1]"].includes(base.hostname))
  )
    return;
  return {
    client,
    secret,
    tenant,
    dir,
    host,
    redirect: origin() + callbackPath,
  };
}
function localConfig() {
  const host = process.env.AGENT360_SOURCE_HOST,
    dir = process.env.AGENT360_SOURCE_APPROVAL_DIR;
  if (!host || !isAbsolute(host) || !dir || !isAbsolute(dir)) return;
  if (
    host !== "/usr/local/bin/source-proxy" &&
    (process.env.AGENT360_SOURCE_SECRET?.length ?? 0) < 32
  )
    return;
  if (!["localhost", "127.0.0.1", "[::1]"].includes(new URL(origin()).hostname))
    return;
  try {
    const info = statSync(dir);
    if (
      !info.isDirectory() ||
      (info.mode & 0o077) !== 0 ||
      info.uid !== process.getuid?.()
    )
      return;
  } catch {
    return;
  }
  return { host, dir };
}
export function methods() {
  return {
    local: !!localConfig(),
    github: !!githubConfig(),
    compose: process.env.AGENT360_SOURCE_HOST === "/usr/local/bin/source-proxy",
  };
}
type Attempt = {
  previous?: string;
  deadline: number;
  state: string;
  verifier: string;
  binding: string;
  kind: "local" | "github";
  claimed: boolean;
};
const attempts = new Map<string, Attempt>();
export function binding(kind: Attempt["kind"]) {
  const config = kind === "local" ? localConfig() : githubConfig();
  if (!config) return;
  return createHash("sha256")
    .update(
      JSON.stringify([
        origin(),
        config,
        kind === "local"
          ? [
              process.env.AGENT360_SOURCE_CONFIG,
              process.env.AGENT360_SOURCE_SECRET,
            ]
          : null,
      ]),
    )
    .digest("hex");
}
export function cancelAttempt(id?: string) {
  if (id) attempts.delete(id);
}
export function begin(
  kind: Attempt["kind"],
  previous?: string,
  prior?: string,
) {
  cancelAttempt(prior);
  for (const [key, value] of attempts)
    if (value.deadline <= Date.now()) attempts.delete(key);
  const scope = binding(kind);
  if (!scope || attempts.size >= 256) return { data: { error: "disabled" } };
  const attempt = randomUUID();
  const state = random(),
    verifier = random();
  const deadline = Date.now() + 300000;
  attempts.set(attempt, {
    kind,
    previous,
    state,
    verifier,
    deadline,
    binding: scope,
    claimed: false,
  });
  if (kind === "local") return { attempt, data: { approval: state, deadline } };
  const config = githubConfig()!;
  const params = new URLSearchParams({
    client_id: config.client,
    redirect_uri: config.redirect,
    state,
    code_challenge: createHash("sha256").update(verifier).digest("base64url"),
    code_challenge_method: "S256",
  });
  return {
    attempt,
    data: { authorize: "https://github.com/login/oauth/authorize?" + params },
  };
}
export function active(id: string, a: Attempt) {
  return (
    attempts.get(id) === a &&
    a.deadline > Date.now() &&
    binding(a.kind) === a.binding
  );
}
export function localApproval(id: string) {
  const a = attempts.get(id);
  if (!a || a.kind !== "local" || a.claimed || !active(id, a)) return;
  const file = join(localConfig()!.dir, a.state);
  try {
    unlinkSync(file);
  } catch {
    return false;
  }
  a.claimed = true;
  return a;
}

export async function githubApproval(
  id: string,
  url: URL,
  request: typeof fetch = fetch,
) {
  const a = attempts.get(id);
  const config = githubConfig();
  const fail = (error: string) => ({ error }) as const;
  if (
    !config ||
    !a ||
    a.kind !== "github" ||
    a.claimed ||
    !active(id, a) ||
    url.origin + url.pathname !== config.redirect ||
    url.searchParams.getAll("state").length !== 1 ||
    url.searchParams.get("state") !== a.state
  )
    return fail("invalid_callback");
  a.claimed = true;
  const code = url.searchParams.get("code");
  if (
    url.searchParams.has("error") ||
    !code ||
    code.length > 1024 ||
    url.searchParams.getAll("code").length !== 1
  ) {
    cancelAttempt(id);
    return fail("cancelled");
  }
  try {
    const response = await request(
      "https://github.com/login/oauth/access_token",
      {
        method: "POST",
        redirect: "error",
        signal: AbortSignal.timeout(10000),
        headers: { Accept: "application/json" },
        body: new URLSearchParams({
          client_id: config.client,
          client_secret: config.secret,
          code,
          redirect_uri: config.redirect,
          code_verifier: a.verifier,
        }),
      },
    );
    if (!response.ok) throw Error();
    const { access_token: token, expires_in } = await response.json();
    if (typeof token !== "string" || !token || token.length > 4096)
      throw Error();
    const userResponse = await request("https://api.github.com/user", {
      redirect: "error",
      signal: AbortSignal.timeout(10000),
      headers: {
        Authorization: "Bearer " + token,
        Accept: "application/vnd.github+json",
        "User-Agent": "Agent360-Studio",
      },
    });
    if (!userResponse.ok) throw Error();
    const userId = (await userResponse.json()).id;
    if (!Number.isSafeInteger(userId) || userId <= 0 || !active(id, a))
      throw Error();
    const user = String(userId);
    const lifetime =
      expires_in === undefined ? 900 : Math.min(Number(expires_in), 900);
    if (!Number.isFinite(lifetime) || lifetime <= 0) throw Error();
    const grant: GitHubGrant = {
      user,
      token,
      tenant: config.tenant,
      config: join(config.dir, user + ".json"),
      host: config.host,
      expires: Date.now() + lifetime * 1000,
    };
    return { attempt: a, grant };
  } catch {
    cancelAttempt(id);
    return fail("github_failed");
  }
}
