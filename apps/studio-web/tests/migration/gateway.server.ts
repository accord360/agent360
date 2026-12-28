import {
  projects,
  matchesProject,
  type ProjectTarget,
} from "./workspace.server";
import { localSource } from "./checkout.server";
import { projectComponents } from "./project-components.server";
import { title, triggeredWorkflows } from "../../src/triggeredWorkflows";
import type { Command, Item } from "../../src/api/index";
import { runQuery } from "../../src/runQuery";
type Result = {
  stream?: Response;
  status: number;
  json?: string;
  session?: string;
  error?: string;
};
const sessions = new Map<
  string,
  {
    token: string;
    expires: number;
    base: string;
    local: boolean;
    target?: ProjectTarget;
  }
>();
function connections(inventory?: ProjectTarget[]) {
  const base = process.env.AGENT360_SERVER || "http://127.0.0.1:3600";
  const configured = JSON.parse(
    process.env.AGENT360_STUDIO_CONNECTIONS || "{}",
  );
  const endpoints = new Map([["default", base]]);
  for (const [name, value] of Object.entries(configured)) {
    if (
      (inventory || name !== "default") &&
      typeof value === "string" &&
      name.trim()
    )
      endpoints.set(name, value);
  }
  const trusted = new Map<string, string>();
  for (const [name, value] of endpoints) {
    const u = new URL(value);
    if (u.username || u.password || u.pathname !== "/" || u.search || u.hash)
      continue;
    if (
      u.protocol === "https:" ||
      (u.protocol === "http:" &&
        ["localhost", "127.0.0.1", "[::1]"].includes(u.hostname))
    )
      trusted.set(name, u.origin);
  }
  if (inventory) {
    const allowed = new Map<string, string>();
    for (const { id } of inventory) {
      const endpoint = trusted.get(id);
      if (
        !endpoint ||
        !Object.hasOwn(configured, id) ||
        !["127.0.0.1", "[::1]"].includes(new URL(endpoint).hostname) ||
        [...allowed.values()].includes(endpoint)
      )
        throw Error("Invalid workspace server");
      allowed.set(id, endpoint);
    }
    return allowed;
  }
  return trusted;
}
function segment(value: string) {
  if (!value || value === "." || value === "..")
    throw new Error("Invalid identifier");
  return encodeURIComponent(value);
}
export async function execute(
  input: Command,
  session?: string,
): Promise<Result> {
  const now = Date.now();
  for (const [id, s] of sessions) if (s.expires < now) sessions.delete(id);
  if (input.action === "disconnect") {
    if (session) sessions.delete(session);
    return { status: 200, json: "{}" };
  }
  const current = sessions.get(session ?? "");
  if (input.action !== "connect" && input.action !== "connections" && !current)
    return { status: 401, error: "Connect with your Studio token." };
  let inventory: ProjectTarget[] | undefined, authorized: Map<string, string>;
  try {
    inventory = await projects();
    authorized = connections(inventory);
  } catch {
    if (session) sessions.delete(session);
    return { status: 403, error: "Workspace unavailable." };
  }
  if (input.action === "connections")
    return {
      status: 200,
      json: JSON.stringify(
        [...authorized].map(([key, name]) =>
          inventory
            ? {
                key,
                name: key + " · " + inventory.find((p) => p.id === key)!.root,
                project: true,
              }
            : {
                key,
                name:
                  (key === "default" && process.env.AGENT360_STUDIO_LABEL) ||
                  key + " · " + name,
              },
        ),
      ),
    };

  const token =
    input.action === "connect"
      ? input.token
      : sessions.get(session ?? "")?.token;
  if (!token || typeof token !== "string")
    return { status: 401, error: "Connect with your Studio token." };
  const connecting = input.action === "connect";
  const base = connecting
    ? authorized.get(input.key ?? (inventory ? "" : "default"))
    : current?.base;
  if (!base) return { status: 403, error: "Unknown connection." };
  const target = inventory?.find(
    (p) => p.id === (connecting ? input.key : current?.target?.id),
  );
  if (
    (inventory && !target) ||
    (!connecting &&
      (JSON.stringify(current?.target) !== JSON.stringify(target) ||
        (target && authorized.get(target.id) !== base)))
  ) {
    if (session) sessions.delete(session);
    return {
      status: 409,
      error: "Project mapping changed. Reconnect to the workspace.",
    };
  }
  const local = target
    ? true
    : connecting
      ? (input.key ?? "default") === "default"
      : current?.local === true;
  const url = new URL(base);
  if (
    url.protocol !== "https:" &&
    !["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)
  )
    return { status: 403, error: "Remote connections require HTTPS." };
  async function call(path: string, body?: unknown, cursor?: number) {
    const start = performance.now();
    const response = await fetch(url.origin + "/v1/admin/" + path, {
      method: body ? "POST" : "GET",
      redirect: "error",
      headers: {
        Authorization: "Bearer " + token,
        ...(input.ticket &&
        (path === "playground" ||
          path === "message-action" ||
          path === "component-test")
          ? { "X-Studio-Confirmation": input.ticket }
          : {}),
        ...(cursor !== undefined
          ? { "Last-Event-ID": String(cursor), Accept: "text/event-stream" }
          : {}),
        "Content-Type": "application/json",
      },
      body: body ? JSON.stringify(body) : undefined,
      signal: AbortSignal.timeout(
        path === "playground" || path === "component-test"
          ? 130000
          : input.action === "agent-surface" ? 15000 : 10000,
      ),
    });
    if (local && process.env.AGENT360_GATEWAY_LOGS === "1") {
      const id = response.headers.get("x-agent360-trace-id") ?? "";
      console.info(
        JSON.stringify({
          operation: "agent360.studio.gateway",
          status: response.status,
          duration_ms: Math.round(performance.now() - start),
          trace_id: /^[a-f0-9]{32}$/.test(id) ? id : undefined,
        }),
      );
    }
    if (!response.ok) throw response;
    if (cursor !== undefined) {
      const text = await response.text();
      return text.split(/\r?\n\r?\n/).flatMap((frame) => {
        const data = frame
          .split(/\r?\n/)
          .filter((line) => line.startsWith("data:"))
          .map((line) => line.slice(5))
          .join("\n");
        return data ? [JSON.parse(data)] : [];
      });
    }
    return response.json();
  }
  try {
    let result: unknown;
    if (typeof input.action !== "string")
      return { status: 403, error: "Invalid action." };
    if (target && !matchesProject(target, await call("application"))) {
      if (session) sessions.delete(session);
      return {
        status: 409,
        error:
          "Project or build mismatch. Reconnect after verifying the target.",
      };
    }
    const localWriter = local && process.env.AGENT360_LOCAL_WRITER === "1";
    if (
      (localWriter || target) &&
      /^(save|restore-agent|publish|sync-.*|source-.*)$/.test(input.action)
    )
      throw new Response(null, { status: 403 });
    if (!local && /^(sync|source|git)-/.test(input.action))
      return {
        status: 403,
        error: "Source access requires the local development connection.",
      };
    if (
      import.meta.env.DEV &&
      session &&
      [
        "source-files",
        "source-review",
        "source-save",
        "sync-preview",
        "sync-apply",
      ].includes(input.action)
    ) {
      const grants = await call("capabilities");
      if (!local || grants.managed || grants.linked)
        throw new Response(null, { status: 403 });
      const { sync } = await import("./source-sync.server");
      return {
        status: 200,
        json: JSON.stringify(await sync(input, session, token, url, call)),
      };
    }
    switch (input.action) {
      case "connect": {
        const rights = await call("capabilities");
        if (rights.version !== "v1")
          return { status: 422, error: "Unsupported Studio API version." };
        if (session) sessions.delete(session);
        const id = crypto.randomUUID();
        sessions.set(id, {
          token,
          base,
          local,
          target,
          expires: now + 3600000,
        });
        return { status: 200, json: JSON.stringify(rights), session: id };
      }
      case "test-component":
        if (
          !input.key?.startsWith("workflow/") &&
          (!input.ticket || !(await call("capabilities")).live_confirmation)
        )
          return {
            status: 428,
            error: "Confirm live component execution on a compatible harness.",
          };
        result = await call("component-test", {
          key: input.key,
          base: input.base,
          input: input.config?.input,
        });
        break;
      case "test-step":
        result = await call("step-test", {
          id: input.id,
          input: input.config?.input,
        });
        break;
      case "schedule-list":
        result = await call("schedules");
        break;
      case "schedule-history":
        result = await call("schedules/" + segment(input.id ?? "") + "?offset=" + (Number.isSafeInteger(input.base) ? input.base : 0));
        break;
      case "schedule-status":
        if (typeof input.config?.paused !== "boolean") return {status:400,error:"Invalid schedule state."};
        result = await call("schedules/" + segment(input.id ?? ""), {paused: input.config.paused});
        break;
      case "run-events":
        result = await call(
          "runs/" + segment(input.id ?? "") + "/events",
          undefined,
          input.base ?? 0,
        );
        break;
      case "trace":
        result = await call("runs/" + segment(input.id ?? "") + "/trace");
        break;
      case "harness-metrics":
        result = await call("harness-metrics");
        break;
      case "runs":
        result = await call("runs?" + runQuery(input));
        break;
      case "message-preview":
        result = await call(input.action, input.config?.content);
        break;
      case "agent-tests":
        result = await call("agent-tests", input.config);
        break;
      case "test-stream": {
        if (!session || !current) return { status: 401 };
        const response = await fetch(
          url.origin + "/v1/admin/agent-tests/stream",
          {
            method: "POST",
            redirect: "error",
            headers: {
              Authorization: "Bearer " + token,
              "Content-Type": "application/json",
              Accept: "text/event-stream",
            },
            body: JSON.stringify(input.config),
            signal: AbortSignal.timeout(70000),
          },
        );
        if (!response.ok || !response.body) throw response;
        const body = response.body.pipeThrough(
          new TransformStream({
            transform(frame, controller) {
              if (
                sessions.get(session) !== current ||
                current.expires <= Date.now()
              )
                controller.error(new Error("Session expired"));
              else controller.enqueue(frame);
            },
          }),
        );
        return {
          status: 200,
          stream: new Response(body, {
            headers: {
              "Cache-Control": "no-store",
              "Content-Type": "text/event-stream",
            },
          }),
        };
      }
      case "message-action":
      case "playground":
        if (!input.ticket || !(await call("capabilities")).live_confirmation)
          return {
            status: 428,
            error:
              "Live execution requires a compatible server and a fresh confirmation.",
          };
        result = await call(input.action, input.config);
        break;
      case "definitions": {
        const params = new URLSearchParams({ limit: "75" });
        if (input.key) params.set("key", input.key);
        if (typeof input.config?.cursor === "string")
          params.set("cursor", input.config.cursor);
        result = await call("definitions?" + params);
        break;
      }
      case "services":
        result = await call("services");
        break;
      case "service-preview": {
        const rights = await call("capabilities");
        if (
          !input.config ||
          !rights.edit ||
          !rights.preview ||
          !rights.publish ||
          !rights.full_catalog
        )
          return { status: 403, error: "Access review unavailable." };
        result = await call("services", input.config);
        break;
      }
      case "managed": {
        const rights = await call("capabilities");
        if (
          rights.version !== "v1" ||
          !rights.managed ||
          !rights.authoring ||
          !rights.deployment ||
          !/^projects\/(create|agent|workflow|preview|publish|deploy|rollback|status|runs|trace)$/.test(
            input.key ?? "",
          )
        )
          throw new Response(null, { status: 403 });
        result = await call(input.key!, input.config);
        break;
      }
      case "git-open":
      case "git-save":
      case "git-review":
      case "git-apply":
      case "git-discard":
      case "git-status":
      case "catalog": {
        const rights = await call("capabilities");
        if (
          input.action !== "catalog" &&
          (!localWriter || !rights.linked || rights.managed)
        )
          throw new Response(null, { status: 403 });
        if (
          rights.version === "v1" &&
          rights.managed &&
          rights.authoring &&
          rights.deployment
        ) {
          result = { projects: await call("projects"), server: url.origin };
          break;
        }
        const app = await call("application");
        if (target && !matchesProject(target, app))
          throw new Response(null, { status: 409 });
        app.server = url.origin;
        const components: Item[] = [];
        const builtins: Item[] = [];
        for (;;) {
          const page = await call(
            "components?limit=200&offset=" + components.length,
          );
          if (page.generation !== app.generation)
            throw new Response(null, { status: 409 });
          if (!components.length)
            for (const builtin of page.builtins ?? [])
              builtins.push({
                kind: "builtin",
                id: builtin.id,
                key: "builtin/" + builtin.id,
                builtin,
              });
          components.push(...page.components);
          if (components.length >= page.total || !page.components.length) break;
        }
        rights.source_sync = false;
        delete rights.checkout;
        delete rights.checkoutExpires;
        if (input.action !== "catalog") {
          if (
            !session ||
            !current ||
            sessions.get(session) !== current ||
            current.expires <= Date.now()
          )
            throw new Response(null, { status: 401 });
          result = await localSource(
            input,
            session,
            url,
            app,
            rights,
            components,
            target,
          );
          break;
        }
        if (rights.linked || localWriter || target) {
          rights.publish = rights.edit = rights.preview = false;
          if (rights.linked && localWriter && session) {
            rights.checkout = await localSource(
              { action: "git-status" },
              session,
              url,
              app,
              rights,
              components,
              target,
            ).catch(() => undefined);
            if (rights.checkout) rights.checkoutExpires = current?.expires;
          }
          rights.linked = true;
        }
        if (
          import.meta.env.DEV &&
          local &&
          !rights.managed &&
          rights.edit &&
          rights.full_catalog
        ) {
          const { allowed } = await import("./source-sync.server");
          rights.source_sync = allowed(token, url, app);
        }
        for (const i of components)
          if (i.kind === "trigger") {
            i.name = title(i.id);
            i.caption =
              i.triggerKind === "message"
                ? "Built-in · User message"
                : i.triggerKind === "cron"
                  ? "Scheduled · UTC"
                  : "Webhook";
            if (i.path === "/v1/webhooks/{trigger}") {
              i.path = i.path.replace("{trigger}", segment(i.id));
              i.url = url.origin + i.path;
            }
          }
        const routes = await triggeredWorkflows(
          components,
          app.generation,
          (i) => call("components/" + segment(i.kind) + "/" + segment(i.id)),
        );
        // Surface bindings are managed exclusively through agent detail.
        result = {
          app,
          rights,
          project:
            rights.read === true &&
            !rights.managed &&
            ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)
              ? projectComponents(
                  app,
                  components,
                  local,
                  rights.full_catalog === true,
                  target,
                )
              : undefined,
          prompts: components
            .filter((i) => i.kind === "prompt")
            .map((i) => i.key),
          components: components
            .filter(
              (i) =>
                ![
                  "binding",
                  "surface-option",
                  "prompt",
                  "surface",
                  "route",
                ].includes(i.kind),
            )
            .concat(routes, builtins),
        };
        break;
      }
      case "agent-surface": {
        const { key, id, config, base } = input;
        const action = config?.action;
        if (!key || !id || !Number.isSafeInteger(base) ||
            typeof action !== "string" ||
            !["details", "manifest", "test", "verify", "save", "begin-dm", "watch-dm"].includes(action))
          return { status: 400, error: "Invalid surface request." };
        // Credentials may travel only through the local harness relay.
        const privateHost = local && !target &&
          ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
        const credentials = action === "verify" || action === "save";
        if (credentials && !privateHost)
          return { status: 403, error: "Connect to the local harness to manage credentials." };
        const agent = segment(key);
        const view = await call("agents/" + agent + "/surfaces/" + segment(id), {
          action, base,
          ...(credentials || action === "manifest"
            ? { mode: config?.mode, origin: config?.origin }
            : {}),
          ...(action === "watch-dm" ? { check_id: config?.check_id } : {}),
          ...(credentials ? { bot_token: config?.bot_token, secret: config?.secret } : {}),
          ...(action === "save"
            ? { revision: config?.revision, team: config?.team, user: config?.user }
            : {}),
        });
        const common = {
          kind: view.kind, enabled: view.enabled, ready: view.ready, can_test: view.can_test,
        };
        if (view.kind === "web") {
          const origin = (local && !target && process.env.AGENT360_PUBLIC_API) || url.origin;
          const endpoint = origin.replace(/\/$/, "") + "/v1/agents/" + agent + "/chat";
          result = { ...common, endpoint, stream: endpoint + "/stream" };
        } else if (view.kind === "slack") {
          result = {
            ...common, can_save: privateHost && view.can_save === true,
            transport: view.transport, host_mode: view.host_mode, origin: view.origin,
            saved_mode: view.saved_mode, saved_origin: view.saved_origin,
            revision: view.revision, pending: view.pending, team: view.team, user: view.user,
            ...(action === "manifest" ? { manifest: view.manifest } : {}),
            ...(action === "begin-dm" ? {
              prompt: view.prompt, check_id: view.check_id, callback: view.callback,
            } : {}),
            ...(action === "begin-dm" || action === "watch-dm" ? { stage: view.stage } : {}),
          };
        } else throw new Response(null, { status: 404 });
        break;
      }
      case "detail":
      case "history": {
        const [kind, ...id] = (input.key ?? "").split("/");
        result = await call(
          "components/" +
            segment(kind) +
            "/" +
            segment(id.join("/")) +
            (input.action === "history" ? "/versions" : ""),
        );
        const detail = result as {
          graph?: { entries?: { path?: string; name: string; url?: string }[] };
        };
        for (const entry of detail.graph?.entries ?? [])
          if (entry.path === "/v1/webhooks/{trigger}")
            entry.url =
              ((local && !target && process.env.AGENT360_PUBLIC_API) ||
                url.origin) +
              entry.path.replace("{trigger}", segment(entry.name));

        break;
      }
      case "agent-history":
        result = await call("agents/" + segment(input.id ?? "") + "/versions");
        break;
      case "restore-agent":
        result = await call("agents/" + segment(input.id ?? "") + "/restore", {
          base: input.base,
          source: input.source,
        });
        break;
      case "release-plan":
      case "release-activate": {
        const rights = await call("capabilities");
        if (!rights.reviewed_deployment || !rights.full_catalog)
          throw new Response(null, { status: 403 });
        result = await call(
          "deployment",
          input.action === "release-plan" ? undefined : (input.config ?? {}),
        );
        break;
      }
      case "save":
        result = await call("drafts", {
          key: input.key,
          base: input.base,
          config: input.config,
        });
        break;
      case "preview":
      case "publish":
      case "validate":
        result = await call(
          "drafts/" + segment(input.id ?? "") + "/" + input.action,
          {},
        );
        break;
      default:
        return { status: 400, error: "Unknown action" };
    }
    if (!session || sessions.get(session) !== current)
      return {
        status: 409,
        error: "Connection changed. Reload this workspace.",
      };
    return { status: 200, json: JSON.stringify(result) };
  } catch (e) {
    const status = e instanceof Response ? e.status : 503;
    if (input.action === "agent-surface") {
      // Never forward an error body for a request that may contain credentials.
      const messages: Record<number, string> = {
        401: "Reconnect to Studio to continue.",
        403: "You do not have access to configure this surface.",
        404: "Surface setup is unavailable. Check the harness version and agent binding.",
        409: "The connection or published configuration changed. Reload before trying again.",
        412: "The workspace or bot differs from the installation for this agent.",
        422: "Check the HTTPS origin, transport and credential formats.",
        502: "Slack could not verify this bot. Check the bot token and network access.",
      };
      return { status, error: messages[status] ?? "Check the harness and its private storage, then reload." };
    }
    if (e instanceof Response && status === 422) {
      const body = await e.json().catch(() => null);
      if (
        typeof body?.error === "string" &&
        /^(Agent|Step) schema /.test(body.error)
      )
        return { status, error: body.error };
      if (input.action === "test-component")
        return {
          status,
          error:
            "Test failed. Check the input against the published contract and verify the configured provider.",
        };
      if (input.action === "test-step")
        return {
          status,
          error: "Step rejected this input. Check its type and value.",
        };
    }
    if (
      typeof input.action === "string" &&
      input.action.startsWith("git-") &&
      status !== 401
    )
      return {
        status,
        error:
          status === 409
            ? "The checkout, draft or review changed. Refresh source and compare again. Your saved draft is retained."
            : status === 422
              ? "Invalid source change. Check the registered fields, approved values, trigger ID and workflow."
              : "Source unavailable. Check the project, mapped files, permissions and sensitive content.",
      };
    if (status === 409 && /^(sync|source)-/.test(input.action))
      return {
        status,
        error:
          "Source, active generation or review changed. Copy unsaved edits and reload before reviewing again.",
      };
    if (input.action === "agent-tests" && status === 409)
      return {
        status,
        error:
          "The baseline, thread or quota changed. Refresh the thread and compare again. Keep a copy of your draft.",
      };
    const messages: Record<number, string> = {
      428: "Confirm this published action again.",
      401: "Studio authorization required. Check your token.",
      403: "You do not have access to this action.",
      404: "Component unavailable.",
      429: "Project quota or request limit reached.",
      409: "A newer revision is active. Reload and review your changes.",
      422:
        input.action === "restore-agent"
          ? "This version is incompatible with the current agent or its allowed connections."
          : "Check the configuration against the field limits.",
    };
    return {
      status,
      error:
        messages[status] ||
        "Cannot reach Agent360. Check the server connection.",
    };
  }
}
