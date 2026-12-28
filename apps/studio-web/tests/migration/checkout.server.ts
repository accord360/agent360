import { request } from "node:http";
import type { App, Command, Item, Rights } from "../../src/api/index";
import type { Checkout, LocalResult } from "../../src/api/checkout";

// The only caller is the authenticated Studio server. There is no browser-
// controlled URL, path, grant or actor in this private IPC request.
export async function localSource(
  input: Command,
  session: string,
  url: URL,
  app: App,
  rights: Rights,
  items: Item[],
  target?: import("./workspace.server").ProjectTarget,
) {
  const origin = new URL(process.env.STUDIO_ORIGIN || "http://127.0.0.1:3612");
  if (
    process.env.AGENT360_LOCAL_WRITER !== "1" ||
    !session ||
    ![url, origin].every((u) => ["127.0.0.1", "[::1]"].includes(u.hostname)) ||
    !rights.linked ||
    !rights.viewer ||
    !rights.read ||
    !rights.full_catalog ||
    rights.managed ||
    app.workspace.tenant !== "local" ||
    app.workspace.environment !== "development" ||
    (target
      ? app.application !== target.application ||
        app.workspace.project !== target.id
      : app.application !== process.env.AGENT360_SOURCE_PROJECT)
  )
    throw new Response(null, { status: 403 });
  const caller = {
    ...app.workspace,
    revision: target?.revision,
    directory: target?.root,
    application: app.application,
    generation: app.generation,
    actor: rights.viewer,
    session,
    author: rights.source_author === true,
    sources: app.sources,
    keys: app.sources
      ? Object.keys(app.sources.entries)
      : items.map((i) => i.key),
  };
  const { action, key, config, ticket } = input;
  const data = JSON.stringify({
    caller,
    request: { action, key, config, ticket },
  });
  if (Buffer.byteLength(data) > 1048576)
    throw new Response(null, { status: 422 });
  return new Promise<Checkout | LocalResult | { saved: true }>(
    (resolve, reject) => {
      const req = request(
        {
          socketPath: "/ipc/writer.sock",
          method: "POST",
          path: "/",
          signal: AbortSignal.timeout(15000),
        },
        (response) => {
          if (response.statusCode !== 200) {
            response.resume();
            reject(new Response(null, { status: response.statusCode ?? 503 }));
            return;
          }
          const chunks: Buffer[] = [];
          response.on("error", reject);
          response.on("data", (chunk) => chunks.push(chunk));
          response.on("end", () => {
            try {
              resolve(JSON.parse(Buffer.concat(chunks).toString()));
            } catch {
              reject(new Error("Invalid writer reply"));
            }
          });
        },
      );
      req.on("error", reject);
      req.end(data);
    },
  );
}
