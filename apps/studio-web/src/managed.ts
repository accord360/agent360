import type { Component } from "./api";

export type Project = {
  tenant: string;
  project: string;
  environment: string;
  applications: string[];
  registry?: {
    models: string[];
    tools: string[];
    bindings: string[];
    steps: string[];
  };
  grants: ("edit" | "publish" | "deploy" | "inspect")[];
};
export type Deployment = {
  revision: number;
  state: "pending" | "active" | "failed";
};
export type ManagedOperations = {
  create: { application: string };
  agent: {
    name: string;
    prompt: string;
    model: string;
    tools: string[];
    bindings: string[];
  };
  workflow: { name: string; steps: string[] };
  preview: Record<string, never>;
  publish: { revision: number };
  deploy: { revision: number };
  rollback: { revision: number };
  status: Record<string, never>;
  runs: Record<string, never>;
  trace: { run: string };
};
export type Results = {
  create: Project;
  agent: Component;
  workflow: Component;
  preview: { revision: number; components: Component[] };
  publish: { revision: number };
  deploy: Deployment;
  rollback: Deployment;
  status: { active?: number; latest?: Deployment };
  runs: { run: string; revision: number }[];
  trace: { run: string; revision: number; spans: string[] };
};
export type Scope = Pick<Project, "tenant" | "project" | "environment">;
export function controlPlane(
  call: (path: string, body?: unknown) => Promise<unknown>,
) {
  return {
    discover: () => call("projects") as Promise<Project[]>,
    request<K extends keyof ManagedOperations>(
      scope: Scope,
      application: string,
      operation: K,
      input: ManagedOperations[K],
      requestId: string = crypto.randomUUID(),
    ): Promise<Results[K]> {
      const { tenant, project, environment } = scope;
      return call("projects/" + operation, {
        tenant,
        project,
        environment,
        application,
        input,
        requestId,
      }) as Promise<Results[K]>;
    },
  };
}
