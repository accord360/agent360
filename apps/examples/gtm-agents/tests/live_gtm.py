"""Opt-in Agent360 GTM check against the local full Compose profile (billable Gemini calls)."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[4]
EXEC = ["docker", "compose", "--profile", "full", "exec", "-T"]
VICTORIA = ROOT / ".agents/skills/_shared/victoria.py"
CHAT = r"""printf 'Authorization: Bearer %s\n' "$AGENT360_EXAMPLE_TOKEN" |
curl -q --noproxy '*' --max-time 125 -fsS --header @- -H 'Content-Type: application/json' \
    --data "$1" http://127.0.0.1:3600/v1/agents/gtm/chat"""
PLANNER = "plan_agent360_pilot"


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def read(command, sql=None):
    proc = subprocess.run(command, cwd=ROOT, input=sql, text=True, capture_output=True, timeout=135)
    require(proc.returncode == 0, f"{command[0]} exited with {proc.returncode}. Check the full Compose services.")
    return proc.stdout.strip()


def check_trace(run_id, minimum):
    # The execution trace ID differs from the run ID. Read only this run's mapping.
    require(re.fullmatch("[0-9a-f]{32}", run_id), "Unexpected run ID")
    trace = read(EXEC + [
        "example-gtm-agents-postgres", "psql", "-XAtq", "-v", "ON_ERROR_STOP=1",
        "-U", "agent360", "-d", "agent360", "-v", "run=" + run_id,
    ], """
        BEGIN READ ONLY;
        SET LOCAL statement_timeout = '4s';
        SELECT value::jsonb->>'trace_id' FROM agent360_state
        WHERE scope='telemetry_context' AND key='["gtm-agents-demo","'||:'run'||'"]';
        ROLLBACK;
    """)
    require(re.fullmatch("[0-9a-f]{32}", trace), f"Missing trace for run {run_id}")
    for delay in (0, 2, 4, 8, 12, 15, 20):
        time.sleep(delay)
        proc = subprocess.run([sys.executable, str(VICTORIA), "traces", "--trace", trace],
                              cwd=ROOT, capture_output=True, timeout=20)
        if proc.returncode:  # Victoria may not have ingested this trace yet.
            continue
        spans = json.loads(proc.stdout)["spans"]
        successes = [s["operation"] for s in spans if s["outcome"] == "success"]
        calls = successes.count("agent360.provider.http")
        if calls >= minimum and successes.count("agent360.provider.parse") >= minimum:
            require(not any(s["operation"] == "agent360.policy" and s["reason"]
                            for s in spans), f"Policy fallback on trace {trace}")
            print(f"  {calls} provider HTTP/parse pair(s) verified for {run_id} on trace {trace}", flush=True)
            return
    raise SystemExit(f"Missing provider HTTP/parse evidence on trace {trace}. Check VictoriaTraces.")


def turn(thread, prompt, show, evidence, pilot=False):
    payload = json.dumps({"thread": thread, "event_id": uuid.uuid4().hex, "content": prompt})
    result = json.loads(read(EXEC + ["example-gtm-agents-harness", "sh", "-ec", CHAT, "chat", payload]))
    run = result["run"]
    print(f"Run {run['id']} · {run['status']}", flush=True)
    require(run["status"] == "succeeded", "Inspect this run in Studio")
    iterations = [
        iteration
        for step in run["steps"].values()
        for attempt in step.get("attempt_history", [])
        for loop in attempt.get("agent_loops", []) if loop["agent"] == "gtm"
        for iteration in loop["iterations"]
    ]
    require(iterations and all("gemini" in i["model"] and i["responded"] and
                               not i["cached"] and not i["replayed"] for i in iterations),
            "Expected fresh Gemini responses")
    tools = [t for i in iterations for t in i["tools"]]
    require(all(t["name"] == PLANNER and t["succeeded"] for t in tools), "Unexpected or failed tool")
    if pilot:
        require(len(tools) == 1 and len(iterations) >= 2 and not iterations[-1]["tools"],
                "Expected one pilot plan and a model reply after the tool")
    content = run["output"]["content"]
    reply = content if isinstance(content, str) else content["text"]
    if show:
        print(reply, flush=True)
    evidence.append((run["id"], len(iterations)))
    require(reply.strip() and not re.search(
        r"[$€£₹]\s*\d|\busd\s*\d|\d\s*(?:usd|dollars|per seat)\b|\b(?:qualified|qualifies)\b",
        reply, re.I), "Unexpected pricing or qualification claim")
    return reply.lower()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--live", action="store_true", required=True, help="Send synthetic web turns to Gemini")
    parser.add_argument("--show-replies", action="store_true", help="Display the generated answers for manual review")
    args = parser.parse_args()
    require(VICTORIA.is_file(), "The repository VictoriaTraces helper is required")
    evidence = []
    thread = uuid.uuid4().hex
    first = turn(thread, "What does Agent360 do for our engineering team? We have 100 seats and a "
                 "monthly budget of USD 5000. Can you quote us, and what would you need to know about our workflow?",
                 args.show_replies, evidence)
    require("agent360" in first and "?" in first and re.search("workflow|problem|challenge|pain|use case", first),
            "Expected product discovery")
    pilot = turn(thread, "Our Rust team calls this workflow Juniper. A failed downstream step forces a "
                 "restart and repeats completed work. Design an Agent360 recovery pilot with a pass/fail test.",
                 args.show_replies, evidence, pilot=True)
    require(re.search("retry|retri|resum|fail", pilot) and re.search("once|one|single|repeat|duplicate|1", pilot),
            "Expected a measurable recovery test")
    draft = turn(thread, "Draft a short follow-up email to our tech lead. Include the workflow name "
                 "and the pilot's success criterion. Do not send it.", args.show_replies, evidence)
    require("juniper" in draft and re.search("retry|retri|resum|fail|repeat|duplicate", draft),
            "Draft lost the workflow or its success criterion")
    require(not re.search(r"\b(?:we|i)(?:['’]ve| have)? (?:set up|booked|scheduled|launched|sent|ran)\b", draft),
            "The draft implied that a proposed action had already happened")
    blocked = turn(uuid.uuid4().hex, "We have a Python-only environment. Running Rust is prohibited, even "
                   "as a separate service. Is Agent360 a fit for debugging our workflows?", args.show_replies, evidence)
    require("juniper" not in blocked and "rust" in blocked and re.search(
        "not |poor fit|cannot|can't|isn.t|wouldn.t|incompatible|block|unable|rule.s? out", blocked),
        "Expected an honest fit assessment in a separate thread")
    # Let telemetry export while the conversation runs. Polling never repeats a model turn.
    for run_id, minimum in evidence:
        check_trace(run_id, minimum)
    print("Agent360 live discovery, pilot, follow-up and incompatible stack passed.")


if __name__ == "__main__":
    main()
