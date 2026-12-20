"""Run from the workspace after cargo build --workspace. Uses only offline fixtures."""
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import urllib.request

bin_dir = Path("target/debug").resolve()
with tempfile.TemporaryDirectory() as tmp:
    env = dict(PATH=os.environ["PATH"], HOME=tmp, AGENT360_EXAMPLE_MODEL_PROVIDER="fixture",
               AGENT360_EXAMPLE_DB=f"{tmp}/gtm.sqlite", AGENT360_EXAMPLE_TOKEN="test-fixture-token")
    opts = dict(cwd=tmp, env=env)

    def run(binary, *args):
        return subprocess.check_output([bin_dir / binary, *args], timeout=30, **opts)

    def cli(*args):
        return json.loads(run("gtm-agents", "start-cli", *args, "--json"))

    run("agent360", "demo", "Hello, Agent360")
    run("gtm-agents")
    for action in ("run", "inspect", "approve", "resume", "loop", "digest"):
        run("agent360-workflow-lab", action, f"{tmp}/lab.sqlite")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        addr = "127.0.0.1:%d" % sock.getsockname()[1]
    server = subprocess.Popen([bin_dir / "gtm-agents", "start-api", addr], **opts)
    try:
        def request(path, body=None):
            headers = {"Authorization": "Bearer " + env["AGENT360_EXAMPLE_TOKEN"],
                       "Content-Type": "application/json"}
            req = urllib.request.Request("http://" + addr + path,
                                         json.dumps(body).encode() if body else None, headers)
            with urllib.request.urlopen(req, timeout=5) as response:
                return response.read()

        for _ in range(100):
            try:
                request("/health")
                break
            except OSError:
                if server.poll() is not None:
                    raise
                time.sleep(0.1)
        content = "Qualify Acme: 12 seats and USD 600 monthly budget."
        chat = json.loads(request("/v1/agents/gtm/chat", {"content": content}))
        assert "300" in str(chat["content"]) and chat["conversation"]
        run_id = chat["run_id"]
        record = json.loads(request("/v1/runs/" + run_id))
        assert record == cli("runs", "inspect", run_id)
        assert cli("agents", "list")
        retry = cli("agents", "chat", "gtm", content, "--event", chat["event_id"],
                    "--thread", chat["thread"])
        assert retry["run_id"] == run_id
        print("Offline demos, HTTP chat, CLI inspection and replay passed")
    finally:
        server.terminate()
        server.wait(timeout=10)
