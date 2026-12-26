import { SourceInventory } from "./SourceInventory";
import {
  Button,
  NativeSelect,
  NativeSelectOption,
  TextField,
} from "@accord360/ui";
import { Link } from "@tanstack/react-router";
import { FolderGit2, RefreshCw, Server, ArrowLeft } from "lucide-react";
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
  disabled:
    "No source connector is configured. Ask the Studio host to enable one. Harness access still works.",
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
    setInstance("");
    setRepo("");
    setBranch("");
    setRepos([]);
    setRefs([]);
    setProjects([]);
    show(undefined);
  }
  function reset() {
    clear();
    providers(undefined);
    expire(0);
  }
  async function run(
    command: SourceCommand,
    accept: (data: SourceResult) => void,
  ) {
    const current = ++seq.current;
    setBusy(true);
    setError("");
    const data: SourceResult = await sourceRequest({ data: command }).catch(
      () => ({ error: "unavailable" }),
    );
    if (current !== seq.current) return;
    setBusy(false);
    if (data.error) {
      show(undefined);
      if (data.error === "expired" || data.error === "denied") reset();
      if (data.error !== "expired" || command.action !== "list")
        setError(
          reasons[data.error] ??
            "Source unavailable. Check the connection and try again.",
        );
      return;
    }
    if (data.expires) expire(data.expires);
    accept(data);
  }
  function ready(data: SourceResult) {
    providers(data.installations);
    choose(
      data.installations?.some((x) => x.provider.local) ? "local" : "hosted",
    );
  }
  useEffect(() => {
    void run({ action: "list" }, (d) => {
      ready(d);
      void run({ action: "status" }, selected);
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
          {!all ? (
            <form
              method="post"
              onSubmit={(e) => {
                e.preventDefault();
                const token = String(
                  new FormData(e.currentTarget).get("access") ?? "",
                );
                e.currentTarget.reset();
                void run({ action: "login", access: token }, ready);
              }}
            >
              <label>
                Source access token
                <TextField
                  type="password"
                  name="access"
                  autoComplete="off"
                  required
                />
              </label>
              <p>
                Use the access token from your trusted connector. Keep provider
                credentials on the host.
              </p>
              <Button disabled={busy} type="submit">
                Connect to source host
              </Button>
            </form>
          ) : (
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
                  <div className="source-modes">
                    {(["local", "hosted"] as const).map((m) => (
                      <Button
                        key={m}
                        variant={mode === m ? "primary" : "secondary"}
                        aria-pressed={mode === m}
                        onClick={() => {
                          clear();
                          choose(m);
                          setError("");
                        }}
                      >
                        {m === "local" ? (
                          <>
                            <FolderGit2 size={16} />
                            Local folder
                          </>
                        ) : (
                          <>
                            <Server size={16} />
                            Hosted Git
                          </>
                        )}
                      </Button>
                    ))}
                  </div>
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
