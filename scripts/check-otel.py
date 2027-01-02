"""Run with uv run --with opentelemetry-proto==1.39.0 scripts/check-otel.py after cargo build --locked --bin gtm-agents."""
import json
import os
import subprocess
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

batches = {}


class Collector(BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers["content-length"]))
        batches.setdefault(self.path, []).append(body)
        self.send_response(200)
        self.send_header("Content-Type", "application/x-protobuf")
        self.send_header("Content-Length", "0")
        self.end_headers()


from gtm_fixture import fixture_command
binary = fixture_command()
with ThreadingHTTPServer(("127.0.0.1", 0), Collector) as server, tempfile.TemporaryDirectory() as tmp:
    Thread(target=server.serve_forever, daemon=True).start()
    env = {"PATH": os.environ["PATH"], "HOME": tmp, "AGENT360_EXAMPLE_MODEL_PROVIDER": "fixture",
               "OTEL_EXPORTER_OTLP_ENDPOINT": f"http://127.0.0.1:{server.server_port}",
               "OTEL_SERVICE_NAME": "fixture-server"}
    output = subprocess.check_output(
        [*binary, "start-cli", "agents", "chat", "gtm", "Qualify Acme: 30 seats and USD 1200 monthly budget.",
         "--event", "private-event", "--thread", "private-thread", "--json"],
        env=env, cwd=tmp, timeout=30)
    run_id = json.loads(output)["run_id"].encode()
    server.shutdown()

for signal in ["logs", "traces", "metrics"]:
    payload = b"".join(batches["/v1/" + signal])
    assert b"fixture-server" in payload and b"agent360.dispatch" in payload
    assert b"private-" not in payload.lower() and b"acme" not in payload.lower()
    assert (run_id in payload) == (signal != "metrics")
print("OTLP traces, logs, metrics and redaction passed")

from opentelemetry.proto.collector.logs.v1.logs_service_pb2 import ExportLogsServiceRequest
from opentelemetry.proto.collector.metrics.v1.metrics_service_pb2 import ExportMetricsServiceRequest
from opentelemetry.proto.collector.trace.v1.trace_service_pb2 import ExportTraceServiceRequest

catalog = json.loads(subprocess.check_output(
    ["cargo", "run", "--locked", "--offline", "--example", "telemetry_catalog"]))
assert catalog == json.loads(Path("apps/studio-web/src/telemetry.json").read_text())
labels = catalog["label"]
allowed = {labels[key]: set(catalog[group].values()) for key, group in
           [("OPERATION", "operation"), ("OUTCOME", "outcome"), ("TRIGGER_KIND", "trigger")]}
assert set(allowed).isdisjoint(catalog["attribute"][key] for key in ("RUN_ID", "TRACE_ID", "SPAN_ID"))


def records(signal, decoder, resource_field, scope_field, record_field):
    for batch in batches["/v1/" + signal]:
        for resource in getattr(decoder.FromString(batch), resource_field):
            for scope in getattr(resource, scope_field):
                yield from getattr(scope, record_field)


def attributes(record):
    return {kv.key: kv.value.string_value for kv in record.attributes}


spans = {}
for span in records("traces", ExportTraceServiceRequest, "resource_spans", "scope_spans", "spans"):
    operation=attributes(span)[labels["OPERATION"]]
    assert operation in catalog["operation"].values()
    assert span.name.split(" · ")[0] == operation
    assert span.end_time_unix_nano >= span.start_time_unix_nano
    assert span.trace_id and span.span_id
    flag = next(kv.value for kv in span.attributes if kv.key == catalog["attribute"]["KEY_STEP"])
    assert flag.WhichOneof("value") == "bool_value"
    if operation in ["agent360.dispatch", "agent360.tool", "agent360.model"]:
        assert flag.bool_value
    if operation == "agent360.storage.read" and attributes(span)[labels["OUTCOME"]] == "success":
        assert not flag.bool_value
    spans[span.trace_id, span.span_id] = span

matched = set()
log_count = 0
for log in records("logs", ExportLogsServiceRequest, "resource_logs", "scope_logs", "log_records"):
    span = spans[log.trace_id, log.span_id]
    assert log.event_name in catalog["event"].values(), log.event_name
    log_count += 1
    assert log.event_name == catalog["event"]["APPLICATION"]
    assert attributes(log)[catalog["attribute"]["LOG_VERSION"]] == "1"
    assert log.body.string_value and log.body.string_value != span.name
    assert log.severity_text in {"INFO", "WARN", "ERROR"} and log.severity_number
    assert log.time_unix_nano == span.end_time_unix_nano
    if attributes(span)[labels["OPERATION"]] == catalog["operation"]["DISPATCH"]:
        assert log.body.string_value == "Run dispatched"
    if attributes(log).get(labels["OUTCOME"]) == "success":
        assert span.name not in {"agent360.storage.read", "agent360.storage.write"}
    for key in [*allowed, catalog["attribute"]["RUN_ID"]]:
        assert attributes(span).get(key) == attributes(log).get(key)
    if attributes(log).get(catalog["attribute"]["RUN_ID"]) == run_id.decode():
        matched.add(log.trace_id)
assert len(matched) == 1
run_spans = [s for s in spans.values() if s.trace_id in matched]
for kind, count in [("DISPATCH", 1), ("WORKFLOW", 1), ("STEP", 3), ("MODEL", 2), ("TOOL", 1)]:
    selected = [s for s in run_spans if attributes(s)[labels["OPERATION"]] == catalog["operation"][kind]]
    assert len(selected) == count, kind
    for span in selected:
        assert " · " in span.name
        if kind != "DISPATCH":
            assert (span.trace_id, span.parent_span_id) in spans
        if kind == "TOOL":
            assert span.name.endswith(" · qualify_lead")
            assert attributes(span)[catalog["attribute"]["CALL"]] == "1"
        if kind == "DISPATCH":
            assert attributes(span)[catalog["attribute"]["QUESTION_REF"]]
    if kind == "MODEL":
        assert sorted(attributes(s)[catalog["attribute"]["TURN"]] for s in selected) == ["1", "2"]
assert 0 < log_count < len(spans)
print(f"Captured {log_count} application logs across {len(spans)} spans")

seen = set()
for metric in records("metrics", ExportMetricsServiceRequest, "resource_metrics", "scope_metrics", "metrics"):
    assert metric.name in catalog["metric"].values(), metric.name
    seen.add(metric.name)
    duration = metric.name == catalog["metric"]["DURATION"]
    assert metric.unit == catalog["unit"]["SECONDS" if duration else "COUNT"]
    for point in getattr(metric, metric.WhichOneof("data")).data_points:
        values = attributes(point)
        assert {labels["OPERATION"], labels["OUTCOME"]} <= values.keys() <= allowed.keys()
        for key, value in values.items():
            assert value in allowed[key], (key, value)
assert {catalog["metric"][key] for key in ("COUNT", "DURATION", "STARTS")} <= seen
print("SDK and Studio catalog, correlated spans and logs, metric units and bounded labels passed")

# A single successful dispatch has one terminal measurement, even though many
# nested operations ran. The scoped IDs must not appear as metric dimensions.
dispatch = catalog["operation"]["DISPATCH"]
terminals = [s for s in spans.values() if attributes(s)[labels["OPERATION"]] == dispatch]
assert len(terminals) == 1 and terminals[0].trace_id in matched
assert attributes(terminals[0])[labels["OUTCOME"]] == catalog["outcome"]["SUCCESS"]
counts = [
    point.as_int
    for metric in records("metrics", ExportMetricsServiceRequest, "resource_metrics", "scope_metrics", "metrics")
    if metric.name == catalog["metric"]["COUNT"]
    for point in metric.sum.data_points
    if attributes(point)[labels["OPERATION"]] == dispatch
]
assert counts == [1], counts

# Return permanent HTTP errors so this test cannot accidentally contact a
# configured external collector or depend on OS port reuse.
class Unavailable(BaseHTTPRequestHandler):
    def do_POST(self):
        self.rfile.read(int(self.headers["content-length"]))
        self.send_error(400, "Fixture collector unavailable")


with ThreadingHTTPServer(("127.0.0.1", 0), Unavailable) as server, tempfile.TemporaryDirectory() as tmp:
    Thread(target=server.serve_forever, daemon=True).start()
    env.update(HOME=tmp, OTEL_EXPORTER_OTLP_ENDPOINT=f"http://127.0.0.1:{server.server_port}")
    result = subprocess.run(
        [*binary, "start-cli", "agents", "chat", "gtm", "Private-fixture-payload",
         "--event", "private-event", "--thread", "private-thread", "--json"],
        env=env, cwd=tmp, timeout=30, capture_output=True, check=True)
    assert json.loads(result.stdout)["run_id"]
    assert b"private-fixture-payload" not in result.stderr.lower()
    server.shutdown()
print("Single dispatch accounting and collector failure passed")
