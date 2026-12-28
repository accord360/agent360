"""Read the Agent360 Compose Victoria stores. Python 3.9+, standard library only."""
import argparse
from collections import Counter
from datetime import datetime, timezone
import json
import math
from pathlib import Path
import re
import subprocess
from urllib.parse import urlencode

ROOT = Path(__file__).resolve().parents[3]
URLS = {
    "traces": "http://victoria-traces:10428/select/jaeger/api/traces",
    "logs": "http://victoria-logs:9428/select/logsql/query",
    "metrics": "http://victoria-metrics:8428/api/v1/query",
}
# Keep the password inside the harness and out of arguments, output and files.
READ = r"""printf 'user = agent360:%s\n' "$(cat /telemetry-key/password)" |
curl -q --config - --noproxy '*' --max-time 8 --max-filesize 4194304 --fail --silent "$1" """


def get(kind, params, suffix=""):
    url = URLS[kind] + suffix
    if params:
        url += "?" + urlencode(params)
    cmd = ["docker", "compose", "--profile", "gtm-agents", "exec", "-T",
           "example-gtm-agents-harness", "sh", "-ec", READ, "victoria-read", url]
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, timeout=15)
    if proc.returncode:
        if b"permission denied" in proc.stderr.lower():
            raise SystemExit("Docker access denied. Use the authorized local Docker context.")
        raise SystemExit(f"Read from {kind} failed (exit {proc.returncode}). "
                         "Check the Compose project, running services and private telemetry access.")
    if len(proc.stdout) > 4194304:
        raise SystemExit("Response too large. Narrow the time window.")
    return proc.stdout


def label(value):
    return value if isinstance(value, str) and re.fullmatch(r"[a-z][a-z0-9_.]{0,79}", value) else None


def ident(value, size=32):
    return value if isinstance(value, str) and re.fullmatch("[a-f0-9]{%d}" % size, value) else None


def utc(seconds):
    return datetime.fromtimestamp(seconds, timezone.utc).isoformat(timespec="milliseconds")


def signals(rows, args):
    if args.summary:
        groups = Counter((r["operation"], r["outcome"], r["reason"]) for r in rows)
        return [dict(operation=k[0], outcome=k[1], reason=k[2], records=n)
                for k, n in groups.most_common()]
    return sorted(rows, key=lambda r: r["time"])


def traces(args, start, end):
    if args.trace:
        raw = get("traces", {}, "/" + args.trace[0])
    else:
        raw = get("traces", dict(service="agent360-gtm", operation=args.operation,
                                 start=start * 1000000, end=end * 1000000, limit=args.limit))
    result = json.loads(raw)
    if result.get("errors") or "data" not in result:
        raise SystemExit("Jaeger search failed. Check the service and trace filter.")
    items = result["data"] or []
    rows = []
    for trace in items:
        tid = ident(trace["traceID"])
        if not tid or (args.trace and tid != args.trace[0]):
            continue
        for span in trace["spans"]:
            op = label(span.get("operationName"))
            if span.get("traceID") != tid or not op or not op.startswith("agent360."):
                continue
            tags = {t["key"]: t.get("value") for t in span.get("tags") or []}
            parent = next((ident(r["spanID"], 16) for r in span.get("references") or []
                           if r.get("refType") == "CHILD_OF" and r.get("traceID") == tid), None)
            rows.append(dict(time=utc(span["startTime"] / 1e6), trace=tid,
                             span=ident(span["spanID"], 16), parent=parent, operation=op,
                             outcome=label(tags.get("outcome")), reason=label(tags.get("agent360.reason")),
                             duration_ms=span["duration"] / 1000))
    return dict(traces=len(items), at_limit=not args.trace and len(items) >= args.limit,
                spans=signals(rows, args))


def logs(args, start, end):
    terms = []
    if args.trace:
        terms.append("trace_id:in(" + ",".join(args.trace) + ")")
    if args.operation:
        terms.append('operation:="' + args.operation + '"')
    params = dict(query=" AND ".join(terms), limit=args.limit, timeout="3s")
    if start is not None:
        params.update(start=start, end=end)
    lines = get("logs", params).splitlines()
    rows = []
    for line in lines:
        if not line.strip():
            continue
        r = json.loads(line)
        tid, op = ident(r.get("trace_id")), label(r.get("operation"))
        if not tid or (args.trace and tid not in args.trace) or not op or not op.startswith("agent360."):
            continue
        if args.operation and op != args.operation:
            continue
        stamp = r.get("_time", "")
        if re.fullmatch(r"[0-9TZ:+.-]{10,40}", stamp):
            rows.append(dict(time=stamp, trace=tid, span=ident(r.get("span_id"), 16),
                             operation=op, outcome=label(r.get("outcome")),
                             reason=label(r.get("agent360.reason"))))
    return dict(records=len(rows), at_limit=len(lines) >= args.limit, events=signals(rows, args))


def metrics(args, start, end):
    def totals(metric):
        selector = '__name__="' + metric + '"'
        if args.operation:
            selector += ',operation="' + args.operation + '"'
        expr = "sum by (operation,outcome) (increase({" + selector + "}[" + str(end-start) + "s]))"
        result = json.loads(get("metrics", dict(query=expr, time=end)))
        if result.get("status") != "success":
            raise SystemExit("VictoriaMetrics query unavailable.")
        samples = {}
        for row in result["data"]["result"]:
            labels = row["metric"]
            op = label(labels.get("operation"))
            n = float(row["value"][1])
            if op and op.startswith("agent360.") and math.isfinite(n) and n >= 0:
                samples[(op, label(labels.get("outcome")))] = n
        return samples

    counts = totals("agent360.operations.total")
    durations = totals("agent360.operation.duration_seconds_sum")
    rows = []
    for key, n in counts.items():
        if n:
            mean = round(1000 * durations[key] / n, 3) if key in durations else None
            rows.append(dict(operation=key[0], outcome=key[1], increase=n, mean_ms=mean))
    return dict(series=len(counts), nonzero=rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("store", choices=URLS)
    parser.add_argument("--trace", action="append", default=[], help="trace ID, repeat for logs")
    parser.add_argument("--operation", help="operation name, e.g. slack.accept")
    parser.add_argument("--minutes", type=int, help="1 to 60, default 5")
    parser.add_argument("--end", help="ISO 8601 with Z or an explicit offset, default now")
    parser.add_argument("--limit", type=int, help="trace or log result limit")
    parser.add_argument("--summary", action="store_true", help="group spans or log records")
    args = parser.parse_args()
    if args.operation is not None:
        if not re.fullmatch(r"[a-z][a-z0-9_.]{0,63}", args.operation):
            parser.error("Invalid operation.")
        args.operation = "agent360." + args.operation.removeprefix("agent360.")
    if len(args.trace) > 50 or any(not ident(t) for t in args.trace):
        parser.error("Use at most 50 lowercase 32-hex trace IDs.")
    if args.store == "metrics" and (args.trace or args.summary or args.limit is not None):
        parser.error("Metrics are aggregates. Use --operation, --minutes and --end.")
    if args.store != "metrics" and not (args.trace or args.operation):
        parser.error("Select --trace or --operation.")
    if args.store == "traces" and args.trace and (
        len(args.trace) != 1 or args.operation or args.minutes is not None or args.end or args.limit is not None
    ):
        parser.error("Use a single trace ID alone to retrieve a complete trace.")
    ceiling = 100 if args.store == "traces" else 2000
    if args.limit is None:
        args.limit = min(ceiling, 200)
    if not 1 <= args.limit <= ceiling:
        parser.error(f"Limit must be between 1 and {ceiling}.")
    start = end = None
    if not args.trace or args.minutes is not None or args.end:
        minutes = args.minutes if args.minutes is not None else 5
        if not 1 <= minutes <= 60:
            parser.error("Use a window of 1 to 60 minutes.")
        dt = datetime.fromisoformat(args.end.replace("Z", "+00:00")) if args.end else datetime.now(timezone.utc)
        if dt.utcoffset() is None:
            parser.error("Include a timezone offset in --end.")
        end = int(dt.timestamp())
        start = end - 60 * minutes
    data = {"traces": traces, "logs": logs, "metrics": metrics}[args.store](args, start, end)
    if start is not None:
        data.update(start_utc=utc(start), end_utc=utc(end))
    print(json.dumps(data, indent=2, allow_nan=False))


if __name__ == "__main__":
    try:
        main()
    except (OSError, subprocess.TimeoutExpired, ValueError, KeyError, TypeError, OverflowError):
        raise SystemExit("Victoria query failed. Check Docker access, time format and response schema.") from None
