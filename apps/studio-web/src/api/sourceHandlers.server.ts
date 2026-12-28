import {
  getCookie,
  setCookie,
  deleteCookie,
  getRequestHeader,
  setResponseHeader,
} from "@tanstack/react-start/server";
import { sourceAction, completeGitHub } from "./sources.server";
import { origin } from "./sourceAuth.server";
import type { SourceCommand, SourceResult } from "./sources";

const sessionKey = "agent360-source",
  attemptKey = "agent360-source-attempt";
function cookieOptions() {
  return {
    path: "/",
    httpOnly: true,
    secure: origin().startsWith("https:"),
    sameSite: "lax" as const,
  };
}
function setSession(id: string) {
  setCookie(sessionKey, id, {
    ...cookieOptions(),
    sameSite: "strict",
    maxAge: 900,
  });
}
export async function handleSource(cmd: SourceCommand): Promise<SourceResult> {
  if (getRequestHeader("origin") !== origin() || !cmd)
    return { error: "denied" };
  const result = await sourceAction(
    cmd,
    getCookie(sessionKey),
    getCookie(attemptKey),
  );
  if (result.attempt)
    setCookie(attemptKey, result.attempt, { ...cookieOptions(), maxAge: 300 });
  if (result.session) setSession(result.session);
  if (result.session || cmd.action === "disconnect" || cmd.action === "cancel")
    deleteCookie(attemptKey, { path: "/" });
  if (cmd.action === "disconnect") deleteCookie(sessionKey, { path: "/" });
  return result.data;
}
export async function githubCallback(request: Request) {
  const result = await completeGitHub(
    getCookie(attemptKey) ?? "",
    new URL(request.url),
  );
  if (result.session) setSession(result.session);
  if (result.data.error !== "invalid_callback")
    deleteCookie(attemptKey, { path: "/" });
  setResponseHeader("Cache-Control", "no-store");
  const reason = result.data.error;
  return new Response(null, {
    status: 303,
    headers: {
      Location:
        "/connect-project" +
        (reason ? "?connection=" + encodeURIComponent(reason) : ""),
      "Cache-Control": "no-store",
      "Referrer-Policy": "no-referrer",
    },
  });
}
