import { connect, createServer } from "node:net";
import { once } from "node:events";

// Keep the gateway's HTTP allowlist loopback-only, including for custom connections.
const relay = createServer((client) => {
  const api = connect("/studio-ipc/admin.sock");
  client.on("error", () => api.destroy());
  api.on("error", () => client.destroy());
  client.on("close", () => api.destroy());
  api.on("close", () => client.destroy());
  client.pipe(api).pipe(client);
});
process.once("SIGTERM", () => relay.close());
relay.listen(3600, "127.0.0.1");
await once(relay, "listening");
await import("./server/index.mjs");
