import { createServerFn } from "@tanstack/react-start";
import {
  getCookie,
  setCookie,
  deleteCookie,
  getRequestHeader,
  setResponseHeader,
} from "@tanstack/react-start/server";

export type Target = {
  instance: string;
  locator: string;
  branch: string;
  commit: string;
};
export type ReviewOperation =
  | { kind: "read"; path: string }
  | { kind: "history" }
  | { kind: "inspect"; id: string }
  | { kind: "preview"; path: string; after: string; previous?: string }
  | {
      kind: "submit";
      path: string;
      after: string;
      previous?: string;
      confirmation: string;
    };
export type ReviewRecord = {
  id: string;
  branch: string;
  base: string;
  head: string | null;
  remote: {
    id: string;
    head: string;
    merged: string | null;
    state: "open" | "closed" | "merged";
  } | null;
};
export type ReviewResult = {
  history?: ReviewRecord[];
  plan?: {
    files: { path: string; before: string; after: string }[];
    owners: string[];
    affected: string[];
    impacts: string[];
  };
  confirmation?: string;
  branch?: string;
  target?: string;
  remote?: ReviewRecord["remote"];
  id?: string;
};
export type SourceCommand =
  | { action: "review"; ticket: string; operation: ReviewOperation }
  | { action: "login"; access: string }
  | { action: "status" | "refresh" | "disconnect" | "list" }
  | { action: "repositories"; instance: string }
  | { action: "refs"; instance: string; locator: string }
  | { action: "projects"; target: Target }
  | { action: "open"; target: Target; project: string };
export type Project = { id: string; application: string; root: string };
export type Installation = {
  provider: { label: string; version: number; local: boolean };
  instance: string;
  installation: string;
  local_apply: boolean;
  review?: { expected_head: boolean } | null;
};
export type Revision = { name: string; commit: string; detached: boolean };
export type View = {
  binding: {
    identity: {
      project: Project;
      instance: string;
      installation: string;
      repository: string;
    };
    locator: string;
    revision: Revision;
    entry_path: string;
    entry_object: string | null;
  };
  verified: boolean;
  runtime_mismatch: boolean;
  local_apply: boolean;
  remote_review: boolean;
  deployed: string | null;
  files: string[];
  components: { key: string; class: string; files: string[] }[];
};
export type SourceResult = {
  review?: ReviewResult;
  reviewTicket?: string;
  installations?: Installation[];
  repositories?: { id: string; locator: string }[];
  refs?: Revision[];
  projects?: Project[];
  view?: View;
  error?: string;
  expires?: number;
};
export const sourceRequest = createServerFn({ method: "POST" })
  .validator((data: SourceCommand) => data)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store");
    const origin = process.env.STUDIO_ORIGIN || "http://127.0.0.1:3612";
    if (getRequestHeader("origin") !== origin) return { error: "denied" };
    const { invoke } = await import("./sources.server");
    const key = "agent360-source";
    const session = getCookie(key);
    const result = await invoke(data, session);
    if (result.session)
      setCookie(key, result.session, {
        path: "/",
        httpOnly: true,
        sameSite: "strict",
        secure: origin.startsWith("https:"),
        maxAge: 900,
      });
    else if (data.action === "disconnect" || result.data.error === "expired")
      deleteCookie(key, { path: "/" });
    return result.data;
  });
