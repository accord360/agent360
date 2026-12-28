import { createServer } from "node:http";
import { chmodSync, rmSync } from "node:fs";
import { database, Writer } from "./writer.ts";
import { Rejected, check, type Binding, type Role } from "./checkout.ts";

const env = process.env;
const socket = "/ipc/writer.sock";
process.umask(0o077);
function bindings(): Binding[] {
  check(env.SOURCE_REPOSITORY && env.SOURCE_BRANCH);
  const common = {
    root: "/repo",
    repository: env.SOURCE_REPOSITORY,
    target: env.SOURCE_BRANCH,
    policy: "local-v1",
  };
  const workspace = env.SOURCE_BINDINGS !== undefined;
  const grants = workspace
    ? JSON.parse(env.SOURCE_BINDINGS!)
    : [
        {
          id: env.SOURCE_PROJECT,
          application: env.SOURCE_APPLICATION,
          root: env.SOURCE_DIRECTORY,
          role: env.SOURCE_ROLE,
          routeTargets: env.SOURCE_ROUTE_TARGETS
            ? JSON.parse(env.SOURCE_ROUTE_TARGETS)
            : undefined,
        },
      ];
  check(Array.isArray(grants) && grants.length > 0 && grants.length <= 128);
  const ids = new Set<string>();
  return grants.map(({ id, application, root, role, routeTargets }) => {
    check(
      typeof id === "string" &&
        id &&
        !ids.has(id) &&
        typeof application === "string" &&
        application &&
        typeof root === "string" &&
        root,
    );
    ids.add(id);
    check(["author", "creator", "prompt", "reviewer", "operator"].includes(role));
    return {
      ...common,
      project: id,
      application,
      directory: root,
      role: role as Role,
      routeTargets,
      ...(workspace ? { workspace: true } : {}),
    };
  });
}
const writer = new Writer(
  database("/state/local.sqlite", "source_reviews.sql"),
  bindings(),
);
rmSync(socket, { force: true });
const server = createServer({ requestTimeout: 10000 }, async (req, res) => {
  try {
    check(req.method === "POST" && req.url === "/");
    const chunks: Buffer[] = [];
    let length = 0;
    for await (const chunk of req) {
      length += chunk.length;
      check(length <= 1048576);
      chunks.push(chunk);
    }
    const { caller, request } = JSON.parse(Buffer.concat(chunks).toString());
    const result = writer.execute(caller, request);
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify(result));
  } catch (error) {
    res.statusCode = error instanceof Rejected ? error.status : 403;
    res.end();
  }
}).listen(socket, () => chmodSync(socket, 0o600));

process.once("SIGTERM", () => server.close());
