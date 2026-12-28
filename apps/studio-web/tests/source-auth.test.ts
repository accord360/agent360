import { test, expect } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import {
  sourceAction,
  completeGitHub,
  invoke,
} from "./migration/sources.server";
import { begin, methods, cancelAttempt } from "./migration/sourceAuth.server";

test("connection methods require host setup and reject the legacy browser login verb", async () => {
  const saved = process.env.AGENT360_GITHUB_HOST,
    local = process.env.AGENT360_SOURCE_APPROVAL_DIR;
  try {
    delete process.env.AGENT360_GITHUB_HOST;
    delete process.env.AGENT360_SOURCE_APPROVAL_DIR;
    expect(methods().local).toBe(false);
    expect(methods().github).toBe(false);
    expect(
      (await sourceAction({ action: "login", access: "secret" } as never)).data
        .error,
    ).toBe("invalid");
    expect((await sourceAction({ action: "local" })).data.error).toBe(
      "disabled",
    );
    expect((await sourceAction({ action: "github" })).data.error).toBe(
      "disabled",
    );
  } finally {
    if (saved !== undefined) process.env.AGENT360_GITHUB_HOST = saved;
    if (local !== undefined) process.env.AGENT360_SOURCE_APPROVAL_DIR = local;
  }
});

test("server-bound GitHub approval rejects replay, preserves selection on cancellation and rotates on account changes", async () => {
  const dir = mkdtempSync(join(tmpdir(), "studio-approval-"));
  const env = { ...process.env };
  const file = join(dir, "state");
  writeFileSync(file, "{}");
  const origin = "http://127.0.0.1:3612";
  Object.assign(process.env, {
    STUDIO_ORIGIN: origin,
    AGENT360_GITHUB_HOST: resolve("tests/github-source-fixture.mjs"),
    AGENT360_GITHUB_TENANT: "local",
    AGENT360_GITHUB_CONFIG_DIR: dir,
    AGENT360_GITHUB_CLIENT_ID: "app",
    AGENT360_GITHUB_CLIENT_SECRET: "server-only",
  });
  try {
    const start = (previous?: string) => {
      const attempt = begin("github", previous);
      const authorization = new URL(attempt.data.authorize!);
      const url = new URL(authorization.searchParams.get("redirect_uri")!);
      url.searchParams.set("state", authorization.searchParams.get("state")!);
      url.searchParams.set("code", "private-code");
      return {
        id: attempt.attempt!,
        url,
        challenge: authorization.searchParams.get("code_challenge"),
      };
    };
    let user = 17,
      calls = 0,
      challenge: string | null;
    const request = async (url: string, opts: RequestInit) => {
      calls++;
      expect(opts.redirect).toBe("error");
      if (url === "https://github.com/login/oauth/access_token") {
        const params = opts.body as URLSearchParams;
        expect(params.get("client_secret")).toBe("server-only");
        expect(
          createHash("sha256")
            .update(params.get("code_verifier")!)
            .digest("base64url"),
        ).toBe(challenge);
        return Response.json({ access_token: "private-user-token" });
      }
      expect(url).toBe("https://api.github.com/user");
      return Response.json({ id: user });
    };
    const complete = (a: ReturnType<typeof start>) => {
      challenge = a.challenge;
      return completeGitHub(a.id, a.url, request as typeof fetch);
    };
    const first = start();
    const forged = new URL(first.url);
    forged.searchParams.set("state", "forged");
    expect((await complete({ ...first, url: forged })).data.error).toBe(
      "invalid_callback",
    );
    expect((await complete({ ...first, id: "wrong-browser" })).data.error).toBe(
      "invalid_callback",
    );
    const wrong = new URL(first.url);
    wrong.host = "localhost:3612";
    expect((await complete({ ...first, url: wrong })).data.error).toBe(
      "invalid_callback",
    );
    expect(calls).toBe(0);
    const accepted = await complete(first);
    expect(accepted.session).toBeTruthy();
    expect(JSON.stringify(accepted.data)).not.toMatch(
      /private-|server-only|secret|credential/,
    );
    expect((await complete(first)).data.error).toBe("invalid_callback");
    expect(calls).toBe(2);
    const cancelled = start(accepted.session);
    cancelled.url.searchParams.set("error", "access_denied");
    expect((await complete(cancelled)).data.error).toBe("cancelled");
    expect(
      (await invoke({ action: "list" }, accepted.session)).data.installations,
    ).toHaveLength(1);
    writeFileSync(file, JSON.stringify({ empty: true }));
    expect((await complete(start(accepted.session))).data.error).toBe(
      "no_github",
    );
    writeFileSync(file, "{}");
    user = 25;
    const second = await complete(start(accepted.session));
    expect(second.session).toBeTruthy();
    expect(second.session).not.toBe(accepted.session);
    expect(
      (await invoke({ action: "list" }, accepted.session)).data.error,
    ).toBe("expired");
    expect(
      (
        await invoke(
          { action: "repositories", instance: "other" },
          second.session,
        )
      ).data.error,
    ).toBe("denied");
    const pending = start(second.session);
    cancelAttempt(pending.id);
    expect((await complete(pending)).data.error).toBe("invalid_callback");
    process.env.AGENT360_GITHUB_TENANT = "other";
    expect((await invoke({ action: "list" }, second.session)).data.error).toBe(
      "expired",
    );
  } finally {
    for (const key of Object.keys(process.env))
      if (key.startsWith("AGENT360_GITHUB_") || key === "STUDIO_ORIGIN")
        delete process.env[key];
    Object.assign(process.env, env);
    rmSync(dir, { recursive: true, force: true });
  }
});
