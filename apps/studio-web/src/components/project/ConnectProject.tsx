import { GitHubProjectForm } from "./GitHubProjectForm";
import { githubInstallations } from "./githubLocation";
import { SourceInventory } from "./SourceInventory";
import { Button, NativeSelect, NativeSelectOption } from "@accord360/ui";
import { Link } from "@tanstack/react-router";
import { FolderGit2, RefreshCw, GitBranch, ArrowLeft } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  sourceRequest,
  type Installation,
  type Project,
  type Revision,
  type View,
  type SourceResult,
  type SourceCommand,
} from "../../api/sources";
import "./ConnectProject.css";
const reasons: Record<string, string> = {
  disabled: "Ask the Studio host to enable this connection.",
  waiting:
    "Approval pending. Run the command on the trusted host, then continue.",
  approval_expired:
    "The local request expired. Choose Open local repository again.",
  cancelled: "GitHub authorization was cancelled. You can try again.",
  invalid_callback:
    "This GitHub sign-in expired or was already used. Start again from Studio.",
  github_failed: "GitHub sign-in failed. Try connecting again.",
  no_github:
    "No authorized GitHub repositories. Ask the owner to check the GitHub App installation and project grants.",
  no_local:
    "No approved checkout is available. Ask the host to check its local repository settings.",
  denied: "Access denied. Check your source grant.",
  expired: "Your source session ended. Connect again.",
  stale:
    "The repository, branch or project changed. Refresh or choose the source again.",
  not_git: "This folder needs a Git repository.",
  missing_commit:
    "No readable commit. Check that the repository has a first commit.",
  missing: "This revision or project is unavailable.",
  limit: "This repository exceeds the discovery limits.",
  throttled: "This provider is busy. Try again later.",
  invalid: "The source identity or project metadata could not be verified.",
};
export function ConnectProject() {
  const [all, providers] = useState<Installation[]>(),
    [mode, choose] = useState<"local" | "hosted">("local");
  const [instance, setInstance] = useState(""),
    [repo, setRepo] = useState(""),
    [branch, setBranch] = useState("");
  const [repos, setRepos] = useState<NonNullable<SourceResult["repositories"]>>(
      [],
    ),
    [refs, setRefs] = useState<Revision[]>([]),
    [projects, setProjects] = useState<Project[]>([]);
  const [methods, setMethods] = useState<SourceResult["methods"]>();
  const [approval, setApproval] = useState<string>();
  const [ticket, setTicket] = useState<string>();
  function selected(s: SourceResult) {
    setTicket(s.reviewTicket);
    show(s.view);
  }
  const [view, show] = useState<View>(),
    [busy, setBusy] = useState(true),
    [error, setError] = useState(""),
    [expires, expire] = useState(0);
  const seq = useRef(0);
  function clear() {
    setTicket(undefined);
    setInstance("");
    setRepo("");
    setBranch("");
    setRepos([]);
    setRefs([]);
    setProjects([]);
    show(undefined);
  }
  function reset() {
    setApproval(undefined);
    clear();
    providers(undefined);
    expire(0);
  }
  async function perform(
    operation: (
      read: (cmd: SourceCommand) => Promise<SourceResult>,
    ) => Promise<void>,
  ) {
    const current = ++seq.current;
    setBusy(true);
    setError("");
    try {
      await operation(async (command) => {
        const data: SourceResult = await sourceRequest({ data: command });
        if (current !== seq.current) throw new Error("stale");
        if (data.error) {
          if (command.action === "refresh") clear();
          if (data.error === "expired" || data.error === "denied") reset();
          if (data.error === "approval_expired") setApproval(undefined);
          throw new Error(data.error);
        }
        if (data.expires) expire(data.expires);
        return data;
      });
    } catch (e) {
      if (current === seq.current) {
        setError(
          (e instanceof Error && reasons[e.message]) ||
            "Source unavailable. Check the connection and try again.",
        );
      }
    } finally {
      if (current === seq.current) setBusy(false);
    }
  }
  function run(command: SourceCommand, accept: (data: SourceResult) => void) {
    return perform(async (read) => accept(await read(command)));
  }
  function ready(data: SourceResult) {
    providers(data.installations);
    choose(
      data.installations?.some((x) => x.provider.local) ? "local" : "hosted",
    );
  }
  useEffect(() => {
    const url = new URL(window.location.href);
    const message = url.searchParams.get("connection");
    if (message)
      window.history.replaceState(window.history.state, "", url.pathname);
    void perform(async (read) => {
      const options = await read({ action: "options" });
      setMethods(options.methods);
      if (options.installations) {
        ready(options);
        selected(await read({ action: "status" }));
      }
      if (message && Object.hasOwn(reasons, message))
        setError(reasons[message]);
    });
    return () => {
      seq.current++;
    };
  }, []);
  useEffect(() => {
    if (!expires) return;
    const timer = setTimeout(
      () => {
        seq.current++;
        setBusy(false);
        reset();
        setError(reasons.expired);
      },
      Math.max(0, expires - Date.now()),
    );
    return () => clearTimeout(timer);
  }, [expires]);
  const choices =
    all?.filter((x) => x.provider.local === (mode === "local")) ?? [];
  const github = githubInstallations(choices);
  const revision = refs.find((r) => r.name === branch);
  const target = {
    instance,
    locator: repo,
    branch,
    commit: revision?.commit ?? "",
  };
  return (
    <main className="source-connect">
      <div>
        <Link to="/">
          <ArrowLeft size={15} /> Back to Studio
        </Link>
        <h1>Connect project</h1>
        <p>Inspect a Git revision independently of your running harness.</p>
        <section className="panel">
          {(!all || !view) && (
            <>
              <div className="source-modes">
                <Button
                  disabled={busy || !methods?.local}
                  variant="secondary"
                  onClick={() =>
                    void run({ action: "local" }, (data) =>
                      setApproval(data.approval),
                    )
                  }
                >
                  <FolderGit2 size={16} />
                  Open local repository
                </Button>
                <Button
                  disabled={busy || !methods?.github}
                  onClick={() =>
                    void run({ action: "github" }, (data) => {
                      if (data.authorize)
                        window.location.assign(data.authorize);
                    })
                  }
                >
                  <GitBranch size={16} />
                  Connect with GitHub
                </Button>
              </div>
              {methods && !methods.local && (
                <p>
                  Local access needs a trusted host with an approved checkout.
                  Enable the local source connector to continue.
                </p>
              )}
              {methods && !methods.github && (
                <p>
                  Ask the Studio host to configure a GitHub App to connect
                  hosted repositories.
                </p>
              )}
              {approval && (
                <div className="github-preview">
                  <strong>Approve this browser on the local host</strong>
                  <p>
                    Run this one-time command for your own request within five
                    minutes.{" "}
                    {methods?.generated &&
                      "Run it in your Studio setup directory. "}
                    Then choose Continue.
                  </p>
                  <code>
                    {methods?.generated
                      ? "docker compose exec -T studio agent360 studio approve-source"
                      : methods?.compose
                        ? "docker compose exec -T example-gtm-agents-studio-web agent360 studio approve-source"
                        : "agent360 studio approve-source"}{" "}
                    {approval}
                  </code>
                  <div className="source-heading">
                    <Button
                      disabled={busy}
                      onClick={() =>
                        void run({ action: "approve" }, (data) => {
                          clear();
                          setApproval(undefined);
                          ready(data);
                        })
                      }
                    >
                      Continue
                    </Button>
                    <Button
                      variant="ghost"
                      onClick={() => {
                        setApproval(undefined);
                        void run({ action: "cancel" }, () => {});
                      }}
                    >
                      Cancel
                    </Button>
                  </div>
                </div>
              )}
            </>
          )}
          {all && !approval && (
            <>
              <div className="source-heading">
                <strong>Project source</strong>
                <Button
                  variant="ghost"
                  onClick={() => {
                    reset();
                    void run({ action: "disconnect" }, () => {});
                  }}
                >
                  Disconnect
                </Button>
              </div>
              {view ? (
                <>
                  <div className="source-heading">
                    <Button
                      variant="secondary"
                      disabled={busy}
                      onClick={() => {
                        clear();
                        void run({ action: "list" }, ready);
                      }}
                    >
                      Switch project
                    </Button>
                    <Button
                      disabled={busy}
                      onClick={() => void run({ action: "refresh" }, selected)}
                    >
                      <RefreshCw size={15} />
                      Refresh
                    </Button>
                  </div>
                  <SourceInventory
                    view={view}
                    ticket={ticket}
                    key={ticket ?? view.binding.revision.commit}
                  />
                </>
              ) : (
                <fieldset disabled={busy}>
                  {all.some((i) => i.provider.local) &&
                    all.some((i) => !i.provider.local) && (
                      <Button
                        variant="secondary"
                        onClick={() => {
                          clear();
                          choose(mode === "local" ? "hosted" : "local");
                        }}
                      >
                        {mode === "local"
                          ? "Other approved providers"
                          : "Local repositories"}
                      </Button>
                    )}
                  {mode === "hosted" && github.length > 0 && (
                    <GitHubProjectForm
                      installations={github}
                      perform={perform}
                      open={selected}
                      clearError={() => setError("")}
                    />
                  )}
                  {!choices.length ? (
                    <p>
                      {mode === "local"
                        ? "No approved local folders. A trusted local resolver is required."
                        : "No hosted installations available for this account."}
                    </p>
                  ) : (
                    <label>
                      Provider and installation
                      <NativeSelect
                        value={instance}
                        onChange={(e) => {
                          const id = e.target.value;
                          clear();
                          setInstance(id);
                          if (id)
                            void run(
                              { action: "repositories", instance: id },
                              (d) => setRepos(d.repositories ?? []),
                            );
                        }}
                      >
                        <NativeSelectOption value="">
                          Choose a connection
                        </NativeSelectOption>
                        {choices.map((x) => (
                          <NativeSelectOption
                            key={x.instance}
                            value={x.instance}
                          >
                            {x.provider.label} · {x.installation} / {x.instance}{" "}
                            · v{x.provider.version}
                          </NativeSelectOption>
                        ))}
                      </NativeSelect>
                    </label>
                  )}
                  {instance && (
                    <label>
                      Repository
                      <NativeSelect
                        value={repo}
                        onChange={(e) => {
                          const v = e.target.value;
                          setRepo(v);
                          setBranch("");
                          setRefs([]);
                          setProjects([]);
                          if (v)
                            void run(
                              { action: "refs", instance, locator: v },
                              (d) => setRefs(d.refs ?? []),
                            );
                        }}
                      >
                        <NativeSelectOption value="">
                          {repos.length
                            ? "Choose a repository"
                            : "No repositories"}
                        </NativeSelectOption>
                        {repos.map((r) => (
                          <NativeSelectOption key={r.id} value={r.locator}>
                            {r.locator}
                          </NativeSelectOption>
                        ))}
                      </NativeSelect>
                    </label>
                  )}
                  {repo && (
                    <label>
                      Revision
                      <NativeSelect
                        value={branch}
                        onChange={(e) => {
                          const b = e.target.value;
                          setBranch(b);
                          setProjects([]);
                          const ref = refs.find((r) => r.name === b);
                          if (ref)
                            void run(
                              {
                                action: "projects",
                                target: {
                                  ...target,
                                  branch: b,
                                  commit: ref.commit,
                                },
                              },
                              (d) => setProjects(d.projects ?? []),
                            );
                        }}
                      >
                        <NativeSelectOption value="">
                          Choose a branch or detached commit
                        </NativeSelectOption>
                        {refs.map((r) => (
                          <NativeSelectOption key={r.name} value={r.name}>
                            {r.detached ? "Detached HEAD" : r.name} ·{" "}
                            {r.commit.slice(0, 12)}
                          </NativeSelectOption>
                        ))}
                      </NativeSelect>
                    </label>
                  )}
                  {projects.map((p) => (
                    <Button
                      variant="secondary"
                      key={p.id}
                      onClick={() =>
                        void run(
                          { action: "open", target, project: p.id },
                          selected,
                        )
                      }
                    >
                      {p.id} · {p.root}
                    </Button>
                  ))}
                </fieldset>
              )}
            </>
          )}
          {busy && <p role="status">Checking source access…</p>}
          {error && <p role="alert">{error}</p>}
        </section>
      </div>
    </main>
  );
}
