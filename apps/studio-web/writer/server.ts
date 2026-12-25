import { createServer } from "node:http";
import { chmodSync, rmSync } from "node:fs";
import { database, Writer } from "./writer.ts";
import { Rejected, check, type Role } from "./checkout.ts";

const env = process.env;
const socket = "/ipc/writer.sock";
process.umask(0o077);
check(
  env.SOURCE_PROJECT &&
    env.SOURCE_APPLICATION &&
    env.SOURCE_REPOSITORY &&
    env.SOURCE_DIRECTORY &&
    env.SOURCE_BRANCH,
);
check(
  ["author", "prompt", "reviewer", "operator"].includes(env.SOURCE_ROLE ?? ""),
);
const writer = new Writer(
  database("/state/local.sqlite", "source_reviews.sql"),
  [
    {
      root: "/repo",
      project: env.SOURCE_PROJECT,
      application: env.SOURCE_APPLICATION,
      repository: env.SOURCE_REPOSITORY,
      directory: env.SOURCE_DIRECTORY,
      target: env.SOURCE_BRANCH,
      policy: "local-v1",
      role: env.SOURCE_ROLE as Role,
    },
  ],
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
