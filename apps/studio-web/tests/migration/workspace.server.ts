import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { isAbsolute } from "node:path";
import type { App } from "../../src/api/index";

export type ProjectTarget = {
  id: string;
  root: string;
  application: string;
  revision: string;
  index_digest: string;
  entry_digest: string;
};
export async function projects(): Promise<ProjectTarget[] | undefined> {
  const {
    AGENT360_WORKSPACE_ROOT: root,
    AGENT360_PROJECT_BINDINGS: bindings,
    AGENT360_WORKSPACE_CLI: cli,
  } = process.env;
  if (root === undefined && bindings === undefined && cli === undefined) return;
  if (!cli || !isAbsolute(cli) || !bindings || !root || !isAbsolute(root))
    throw Error("Invalid workspace");
  const { stdout } = await promisify(execFile)(cli, ["projects", "list"], {
    timeout: 3000,
    maxBuffer: 131072,
    env: { AGENT360_WORKSPACE_ROOT: root, AGENT360_PROJECT_BINDINGS: bindings },
  });
  return JSON.parse(stdout);
}

export function matchesProject(target: ProjectTarget, app: App) {
  const descriptor = app.sources?.entries["application/" + target.application];
  return (
    app.workspace?.project === target.id &&
    app.workspace.tenant === "local" &&
    app.workspace.environment === "development" &&
    app.application === target.application &&
    app.sources?.project === target.application &&
    target.index_digest === app.sources.index_digest &&
    descriptor?.files[0]?.digest === target.entry_digest
  );
}
