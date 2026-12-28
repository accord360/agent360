#!/usr/bin/env node
// Isolated source RPC fixture used by github-location-browser.mjs.
import {
  readFileSync,
  writeFileSync,
  existsSync,
  appendFileSync,
} from "node:fs";
import { join } from "node:path";
import { dirname } from "node:path";
const github = !!process.env.AGENT360_GITHUB_USER_ID;
const dir = github
  ? dirname(process.env.AGENT360_SOURCE_CONFIG)
  : process.env.AGENT360_SOURCE_PROVIDER_FIXTURE;
const { request, session } = JSON.parse(readFileSync(0, "utf8"));
if (!dir || !/^[a-f0-9-]{36}$/.test(session)) process.exit(1);
const file = join(dir, session);
const state = JSON.parse(readFileSync(join(dir, "state"), "utf8"));
const locator = "accord360/agent360",
  instance = "gh";
const project = {
  id: "default",
  application: "gtm-agents-demo",
  root: "apps/examples/gtm-agents",
};
const revision = { name: "main", commit: state.commit, detached: false };
const identity = {
  tenant: "local",
  instance,
  installation: "test",
  repository: "42",
  project,
};
const view = {
  binding: {
    identity,
    locator,
    revision,
    entry_path: "src/agent360_src/project.rs",
  },
  files: ["src/main.rs"],
  components: [],
  deployed: "d".repeat(40),
};
appendFileSync(join(dir, "calls"), JSON.stringify(request) + "\n");
function respond() {
  if (state.empty) return { installations: [] };
  if (state.denied) return { error: "denied" };
  switch (request.action) {
    case "list":
      return {
        installations: [
          {
            instance,
            installation: "test",
            provider: {
              key: github ? "github" : "local",
              label: github ? "GitHub" : "Local Git",
              version: 1,
              local: !github,
            },
          },
        ],
      };
    case "repositories":
      return { repositories: [{ id: "42", locator }] };
    case "refs":
      return { refs: [revision] };
    case "projects":
      return { projects: [project] };
    case "open":
      if (request.target.commit !== revision.commit) return { error: "stale" };
      writeFileSync(file, "open");
      return { view };
    case "status":
      return existsSync(file)
        ? { view, expires: Date.now() + (state.ttl ?? 60000) }
        : {};
    case "disconnect":
      return {};
    default:
      return { error: "invalid" };
  }
}
if (state.slow && request.action === "repositories")
  await new Promise((resolve) => setTimeout(resolve, 500));
console.log(JSON.stringify(respond()));
