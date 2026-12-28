// Development-only bridge. The connector owns its credential and selection state.
import { execFile, execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import {
  chmodSync,
  existsSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:net";

process.umask(0o077);
const socket = "/source-ipc/source.sock";
const token = "/state/token";
const config = "/state/source.json";
const root = "/repo";
const locator = process.env.SOURCE_REPOSITORY;
if (!locator || !/^[\w.-]+\/[\w.-]+$/.test(locator))
  throw Error("Invalid repository label");
const id = execFileSync("agent360", ["sources", "identify"], {
  encoding: "utf8",
  env: { PATH: process.env.PATH, AGENT360_LOCAL_CHECKOUT: root },
}).trim();
if (!existsSync(token))
  writeFileSync(token, randomBytes(32).toString("hex"), { flag: "wx" });
const secret = readFileSync(token, "utf8").trim();
if (!/^[a-f0-9]{64}$/.test(secret))
  throw Error("Invalid local connector credential");
const actor = { tenant: "local", principal: "developer" };
const registration = {
  ...actor,
  state: "/state/selections.sqlite",
  installations: [
    {
      adapter: { provider: "local", root },
      grant: {
        ...actor,
        instance: "desktop",
        installation: "workstation",
        expires_ms: Date.now() + 7 * 86400000,
        repositories: [{ id, locator }],
      },
      projects: [
        {
          repository: id,
          project: {
            id: "default",
            root: "apps/examples/gtm-agents",
            application: "gtm-agents-demo",
          },
        },
      ],
    },
  ],
};
if (existsSync(config)) {
  const previous = JSON.parse(readFileSync(config, "utf8")).installations[0]
    .grant.repositories[0];
  if (previous.id !== id || previous.locator !== locator)
    throw Error("Checkout identity changed. Review the local source binding.");
}
writeFileSync(config, JSON.stringify(registration));
const env = {
  PATH: process.env.PATH,
  AGENT360_SOURCE_CONFIG: config,
  AGENT360_SOURCE_SECRET: secret,
};
rmSync(socket, { force: true });
const server = createServer({ allowHalfOpen: true }, (client) => {
  client.on("error", () => client.destroy());
  client.setTimeout(28000, () => client.destroy());
  const chunks = [];
  let length = 0;
  client.on("data", (chunk) => {
    length += chunk.length;
    if (length > 16384) return client.destroy();
    chunks.push(chunk);
  });
  client.on("end", () => {
    if (client.destroyed) return;
    // Only the private Studio IPC volume reaches this bridge. The gateway
    // has already verified a one-time approval for this browser.
    let packet;
    try {
      packet = JSON.parse(Buffer.concat(chunks).toString());
      if (
        !/^[a-f0-9-]{36}$/.test(packet.session) ||
        ![
          "list",
          "repositories",
          "refs",
          "projects",
          "open",
          "status",
          "refresh",
          "disconnect",
        ].includes(packet.request.action)
      )
        throw Error();
    } catch {
      client.end('{"error":"denied"}');
      return;
    }
    const child = execFile(
      "agent360",
      ["sources", "rpc"],
      { env, timeout: 26000, maxBuffer: 1048577 },
      (error, stdout) => {
        client.end(error ? '{"error":"unavailable"}' : stdout);
      },
    );
    client.on("close", () => {
      if (child.exitCode === null) child.kill();
    });
    child.stdin.on("error", () => client.destroy());
    child.stdin.end(
      JSON.stringify({
        access: secret,
        session: packet.session,
        request: packet.request,
      }),
    );
  });
});
server.maxConnections = 12;
server.listen(socket, () => chmodSync(socket, 0o600));
process.once("SIGTERM", () => server.close());
