"""Resolve the test-only GTM CLI using Cargo artifact metadata."""
import json
import subprocess


def fixture_command():
    output = subprocess.check_output([
        "cargo", "test", "--locked", "-p", "agent360-gtm-agents", "--test",
        "terminal", "--no-run", "--message-format=json",
    ], text=True)
    for line in output.splitlines():
        item = json.loads(line)
        if item.get("target", {}).get("name") == "terminal" and item.get("executable"):
            return [item["executable"], "--fixture"]
    raise RuntimeError("Missing GTM test executable")
