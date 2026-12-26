"""Offline GTM acceptance worker for trusted repository fixtures on macOS.
Only the disposable checkout, pre-cached Rust dependencies, system toolchains
and private output directories are available to build processes.
"""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
APP = Path("apps/examples/gtm-agents")
SRC = APP / "src/agent360_src"
ENV = dict(PATH="/usr/bin:/bin:/usr/sbin:/sbin", GIT_CONFIG_GLOBAL="/dev/null",
           GIT_CONFIG_NOSYSTEM="1", GIT_TERMINAL_PROMPT="0")


def git(cwd, *args):
    return subprocess.check_output(
        ["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", *args],
        cwd=cwd, env=ENV, text=True).strip()


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


class Worker:
    def __init__(self, root):
        self.root = root
        self.repo = root / "integrated"
        sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        cache = root / "cargo"
        cache.mkdir(exist_ok=True)
        if not (cache / "registry").exists():
            shutil.copytree(Path.home()/".cargo/registry", cache/"registry")
        self.env = {**ENV, "HOME": str(root), "CARGO_HOME": str(cache),
                    "TMPDIR": str(root), "PATH": sysroot + "/bin:/Library/Developer/CommandLineTools/usr/bin:" + ENV["PATH"],
                    "SDKROOT": "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk",
                    "CARGO_NET_OFFLINE": "true", "RUST_TEST_THREADS": "1",
                    "CARGO_TARGET_DIR": str(root/"target"), "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_PROFILE_DEV_STRIP": "none",
                    "SSL_CERT_FILE": "/etc/ssl/cert.pem"}
        self.profile = f"""(version 1)
        (deny default) (import "dyld-support.sb") (allow syscall* mach-bootstrap)
        (allow process* sysctl-read mach-lookup file-read-metadata file-map-executable ipc-posix*) (allow signal (target self))
        (allow file-read* (subpath "/private/var/db/timezone") (subpath "/usr") (subpath "/bin") (subpath "/System")
            (subpath "/Library/Developer") (subpath "/Applications/Xcode.app")
            (subpath "/private/etc") (subpath "/dev") (subpath {json.dumps(sysroot)}))
        (allow file-read* file-write* (subpath {json.dumps(str(root))}) (literal "/dev/null"))"""

    def run(self, *args, extra=None, capture=False):
        return subprocess.run(["/usr/bin/sandbox-exec", "-p", self.profile, *args],
                              cwd=self.repo, env={**self.env, **(extra or {})}, check=True,
                              text=True, stdout=subprocess.PIPE if capture else None, timeout=900).stdout

    def cargo(self, command, *args, capture=False):
        return self.run("cargo", command, "--locked", "--offline", "-p", "agent360-gtm-agents",
                        "--bin", "gtm-agents", *args, capture=capture)


    def build(self, approved):
        commit = git(self.repo, "rev-parse", "HEAD")
        tree = git(self.repo, "rev-parse", "HEAD^{tree}")
        assert tree == git(self.repo, "rev-parse", approved + "^{tree}")
        assert not git(self.repo, "status", "--porcelain", "--ignored")
        self.cargo("build", "--quiet")
        app = self.root / "target/debug/gtm-agents"
        self.run(app, "check-sources")
        inventory = json.loads(self.run(app, "inspect-sources", capture=True))
        events = self.cargo("test", "--no-run", "--message-format=json", capture=True)
        binary, = [Path(e["executable"]) for e in map(json.loads, events.splitlines())
                   if e.get("executable") and e["profile"]["test"]]
        for test in ["compiled_declaration_matches_checkout", "agent_owned_bindings_preserve"]:
            output = self.run(binary, test, capture=True)
            assert "1 passed" in output, output
        assert git(self.repo, "rev-parse", "HEAD") == commit
        assert not git(self.repo, "status", "--porcelain", "--ignored")
        retained = self.root / commit
        retained.mkdir()
        shutil.copy2(binary, retained/"worker")
        shutil.copy2(app, retained/"gtm-agents")
        manifest = dict(commit=commit, tree=tree, approved_head=approved,
                        artifact=sha(binary), cli=sha(app), lock=sha(self.repo/"Cargo.lock"),
                        toolchain=self.run("rustc", "-V", capture=True).strip())
        (retained/"manifest.json").write_text(json.dumps(manifest))
        return retained, inventory

    def activate(self, release, phase):
        m = json.loads((release/"manifest.json").read_text())
        assert sha(release/"worker") == m["artifact"]
        assert sha(release/"gtm-agents") == m["cli"]
        extra = {"FIXTURE_" + key.upper(): value for key, value in m.items()}
        extra.update(FIXTURE_PHASE=phase, FIXTURE_DATABASE=str(self.root/"runtime.sqlite"))
        output = self.run(release/"worker", "publication_worker", "--ignored", "--nocapture",
                          extra=extra, capture=True)
        assert f"verified {phase}" in output
        print(next(line for line in output.splitlines() if "verified " in line), flush=True)


def fixture(root):
    editor = root/"editor"
    editor.mkdir()
    git(editor, "init", "-q", "-b", "main")
    # Only source inputs from this workspace. No local Git history, env, databases or targets.
    paths = git(ROOT, "ls-files", "--cached",
                "Cargo.toml", "Cargo.lock", "packages", "apps", "agent360.workspace.json",
                "rust-toolchain.toml", "scripts", "docs", "README.md").splitlines()
    paths.extend([
        "apps/examples/gtm-agents/tests/support/publication.rs",
        "packages/sdk/tests/support/publication.json",
        "packages/application/src/releases/reviewed/publication.rs",
        "packages/application/src/releases/reviewed/publication/studio.rs",
        "packages/application/src/releases/reviewed/publication/migration.rs",
    ])
    for name in set(paths):
        src = ROOT/name
        if not src.is_file() or src.is_symlink() or src.name.startswith(".env"):
            continue
        (editor/name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, editor/name)
    settings = editor/SRC/"settings/agent-defaults.json"
    settings.write_text(settings.read_text().replace('"gtm": 8', '"gtm": 4'))
    git(editor, "add", ".")
    git(editor, "commit", "-qm", "original")
    worker = Worker(root)
    git(root, "clone", "-q", "--no-local", str(editor), str(worker.repo))
    base = git(editor, "rev-parse", "HEAD")
    original, before = worker.build(base)
    worker.activate(original, "original")
    git(editor, "switch", "-qc", "review")
    edits = json.loads((editor/"packages/sdk/tests/support/publication.json").read_text())
    for path, old, new in edits:
        f = editor/SRC/path
        text = f.read_text()
        f.write_text(text + new if old is None else text.replace(old, new))
    assert set(git(editor, "diff", "--name-only").splitlines()) == {str(SRC/e[0]) for e in edits}
    git(editor, "commit", "-qam", "four edits")
    head = git(editor, "rev-parse", "HEAD")
    git(editor, "switch", "-q", "main")
    git(editor, "merge", "--no-ff", "-qm", "reviewed", "review")
    git(worker.repo, "pull", "--ff-only", "-q")
    updated, after = worker.build(head)
    assert set(before["entries"]) == set(after["entries"])
    worker.activate(updated, "integrated")
    worker.activate(original, "rollback")
    prompt = editor/SRC/"agents/prompts/gtm.md"
    prompt.write_text(prompt.read_text() + "Developer fixture\n")
    git(editor, "commit", "-qam", "prompt only")
    git(worker.repo, "pull", "--ff-only", "-q")
    developer, refreshed = worker.build(git(editor, "rev-parse", "HEAD"))
    assert after["entries"]["prompt/gtm"] != refreshed["entries"]["prompt/gtm"]
    worker.activate(developer, "developer")
    # Generate only in the proposal checkout. The worker must verify committed
    # metadata and must never repair a stale generated index during publication.
    git(editor, "switch", "-qc", "report")
    declaration = editor/SRC/"project.rs"
    declaration.write_text(declaration.read_text().replace(
        "ENABLE_QUALIFICATION_REPORT: bool = false", "ENABLE_QUALIFICATION_REPORT: bool = true"))
    worker.repo = editor
    worker.cargo("build", "--quiet")
    cli = root/"target/debug/gtm-agents"
    try:
        worker.run(cli, "check-sources", capture=True)
    except subprocess.CalledProcessError:
        pass
    else:
        raise AssertionError("stale report metadata was accepted")
    worker.run(cli, "generate-sources")
    git(editor, "commit", "-qam", "enable report and generated ownership")
    report_head = git(editor, "rev-parse", "HEAD")
    git(editor, "switch", "-q", "main")
    git(editor, "merge", "--no-ff", "-qm", "report", "report")
    worker.repo = root/"integrated"
    git(worker.repo, "pull", "--ff-only", "-q")
    report, inventory = worker.build(report_head)
    entries = inventory["entries"]
    for prefix, count in [("workflow/",9), ("agent/",2), ("table/",2), ("tool/",1)]:
        assert sum(key.startswith(prefix) for key in entries) == count
    for test in ["reporting_publication_preserves_receipts", "release_report_recovers_only"]:
        output = worker.run(report/"worker", test, capture=True)
        assert "1 passed" in output, output
    print("verified reporting build and recovery", flush=True)
    for phase in ["squash", "rebase"]:
        git(editor, "switch", "-qc", phase, base)
        if phase == "squash":
            git(editor, "merge", "--squash", "review")
            git(editor, "commit", "-qm", phase)
        else:
            git(editor, "commit", "--allow-empty", "-qm", "new base")
            git(editor, "rebase", "--onto", phase, base, head)
        assert git(editor, "rev-parse", "HEAD^{tree}") == git(editor, "rev-parse", head+"^{tree}")
        git(editor, "commit", "--allow-empty", "-qm", "unrelated")
        prompt.write_text("unreviewed")
        git(editor, "add", ".")
        assert git(editor, "write-tree") != git(editor, "rev-parse", head+"^{tree}")
        git(editor, "restore", "--staged", "--worktree", str(SRC/"agents/prompts/gtm.md"))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("verification requires Python assertions")
    with tempfile.TemporaryDirectory(prefix="agent360-publish-") as tmp:
        fixture(Path(tmp).resolve())
