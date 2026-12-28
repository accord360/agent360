import { test, expect } from "bun:test";
import {
  parseLocation,
  githubInstallations,
  lookupLocation,
} from "../src/components/project/githubLocation";
import type { SourceCommand, Installation } from "../src/api/sources";
const locator = "accord360/agent360",
  root = "apps/examples/gtm-agents";
const base = "https://github.com/" + locator + "/tree/";
const url = base + "main/" + root;
const commit = "a".repeat(40);
const project = { id: "default", application: "gtm-agents-demo", root };
const ref = (name: string) => ({ name, commit, detached: false });
test("only the hosted GitHub key enables lookup", () => {
  const installs = ["github", "private", "github"].map((key, i) => ({
    provider: { key, local: i === 2, label: "GitHub" },
  })) as Installation[];
  expect(githubInstallations(installs)).toEqual([installs[0]]);
});
test("GitHub tree links preserve folder boundaries before normalization", () => {
  expect(parseLocation(url)).toEqual({ locator, path: "main/" + root });
  expect(parseLocation(base + "main/a%20b/")?.path).toBe("main/a b");
  for (const input of [
    url.replace("https", "http"),
    url.replace("github.com", "github.com.invalid"),
    url.replace("github.com", "token@github.com"),
    url.replace(".com", ".com:8443"),
    url + "?x",
    url + "#x",
    url + "\n",
    url.replace("tree", "blob"),
    base + "main",
    ...[
      "../a",
      "%2E./x",
      "%5c",
      "%2f",
      "%252F",
      "%",
      "a//b",
      "%00",
      "a".repeat(2048),
    ].map((path) => base + "main/" + path),
  ])
    expect(parseLocation(input)).toBeUndefined();
});
const read = async (cmd: SourceCommand) => {
  switch (cmd.action) {
    case "repositories":
      return { repositories: [{ id: "1", locator }] };
    case "refs":
      return { refs: ["main", "feature", "feature/one"].map(ref) };
    case "projects":
      return {
        projects: [{ ...project, id: "sibling", root: "other" }, project],
      };
    default:
      throw Error("unexpected operation");
  }
};
test("choose overlapping branch prefixes explicitly and match only the exact project directory", async () => {
  const link = base + "feature/one/" + root;
  expect(await lookupLocation(link, "gh", read)).toEqual({
    branches: [ref("feature"), ref("feature/one")],
  });
  expect(await lookupLocation(link, "gh", read, "feature/one")).toEqual({
    target: { instance: "gh", locator, branch: "feature/one", commit },
    projects: [project],
  });
  for (const input of [
    url + "/src",
    url.replace("main", "missing"),
    url.replace("accord360", "unknown"),
  ])
    expect(await lookupLocation(input, "gh", read)).toHaveProperty("error");
  expect(
    await lookupLocation(url, "gh", async () => ({ repositories: [] })),
  ).toHaveProperty("error");
});
