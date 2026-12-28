import type {
  Installation,
  Project,
  Revision,
  SourceCommand,
  SourceResult,
  Target,
} from "../../api/sources";

export function githubInstallations(installations: Installation[]) {
  return installations.filter(
    ({ provider }) => !provider.local && provider.key === "github",
  );
}

// Inspect the raw path before any URL parser can collapse dot segments.
export function parseLocation(input: string) {
  if (input.length > 2048 || /[\s\\?#]/u.test(input)) return;
  const match =
    /^https:\/\/github\.com\/([a-z0-9-]+)\/([a-z0-9_.-]+)\/tree\/(.+)$/i.exec(
      input,
    );
  if (!match || /^\.{1,2}$/.test(match[2])) return;
  try {
    const parts = match[3]
      .replace(/\/$/, "")
      .split("/")
      .map(decodeURIComponent);
    if (
      parts.length < 2 ||
      parts.some(
        (p) =>
          !p || p === "." || p === ".." || /[\p{Cc}\\/]|%[0-9a-f]{2}/iu.test(p),
      )
    )
      return;
    return { locator: match[1] + "/" + match[2], path: parts.join("/") };
  } catch {
    return;
  }
}

type Lookup =
  | { error: string }
  | { branches: Revision[] }
  | { target: Target; projects: Project[] };
type Read = (
  command: Extract<
    SourceCommand,
    { action: "repositories" | "refs" | "projects" }
  >,
) => Promise<SourceResult>;

export async function lookupLocation(
  input: string,
  instance: string,
  read: Read,
  branch?: string,
): Promise<Lookup> {
  const location = parseLocation(input);
  if (!location)
    return {
      error:
        "Paste an HTTPS GitHub folder link with a branch and project directory.",
    };
  const { repositories } = await read({ action: "repositories", instance });
  const approved = repositories?.filter(
    (r) => r.locator.toLowerCase() === location.locator.toLowerCase(),
  );
  if (approved?.length !== 1)
    return {
      error:
        "Repository unavailable. Check the GitHub installation and repository access.",
    };
  const locator = approved[0].locator;
  const { refs } = await read({ action: "refs", instance, locator });
  const branches =
    refs?.filter(
      (r) => !r.detached && location.path.startsWith(r.name + "/"),
    ) ?? [];
  if (!branch && branches.length > 1) return { branches };
  const ref = branch ? branches.find((r) => r.name === branch) : branches[0];
  if (!ref)
    return {
      error:
        "Branch unavailable. Check the link or select a revision manually.",
    };
  const target = { instance, locator, branch: ref.name, commit: ref.commit };
  const root = location.path.slice(ref.name.length + 1);
  const { projects } = await read({ action: "projects", target });
  const matches = projects?.filter((p) => p.root === root);
  return matches?.length
    ? { target, projects: matches }
    : {
        error:
          "No accessible Agent360 project at this directory. Check the folder link.",
      };
}
