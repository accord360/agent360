import { useEffect, useState } from "react";
import { Card, CardHeader, CardBody, Button } from "@accord360/ui";
import { getHarnessMetrics, type HarnessMetrics } from "../api/metrics";
import "./HarnessActivity.css";

export function MetricsTable({ data, historical = false, shared = false }: { data: HarnessMetrics; historical?: boolean; shared?: boolean }) {
  if (data.status === "disabled")
    return <p>VictoriaMetrics is not configured for this harness.</p>;
  if (data.status !== "ok")
    return <p role="status">VictoriaMetrics unavailable. Refresh to retry.</p>;
  const time = (seconds: number) =>
    new Date(seconds * 1000).toLocaleTimeString();
  const priority = [
    "workflow",
    "model",
    "provider.parse",
    "policy",
    "tool",
    "reply",
    "slack.work",
    "delivery",
    "http",
  ];
  const rank = (name: string) => {
    const i = priority.indexOf(name.replace(/^agent360[.]/, ""));
    return i < 0 ? priority.length : i;
  };
  const rows = [...data.rows].sort(
    (a, b) => rank(a.operation) - rank(b.operation),
  );
  return (
    <>
      {!shared && <p>
        VictoriaMetrics · {historical ? new Date(data.end * 1000).toLocaleDateString() + " · " : "Last "}{data.seconds / 60} minutes ·{" "}
        {time(data.end - data.seconds)} – {time(data.end)} local time
      </p>}
      {!rows.length ? (
        <p>No operation activity in this window.</p>
      ) : (
        <>
          <small>
            Counts include nested operations across the harness. One workflow
            can make several model calls.
          </small>
          <div className="metric-scroll">
            <table>
              <thead>
                <tr>
                  <th>Operation</th>
                  <th>Outcome</th>
                  <th>Count</th>
                  <th>Per minute</th>
                  <th>Mean duration</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={r.operation + ":" + r.outcome}>
                    <th scope="row">
                      {r.operation.replace(/^agent360[.]/, "")}
                    </th>
                    <td data-outcome={r.outcome}>{r.outcome}</td>
                    <td>{Math.round(r.count).toLocaleString()}</td>
                    <td>{((60 * r.count) / data.seconds).toFixed(1)}</td>
                    <td>
                      {r.mean_ms == null
                        ? "—"
                        : r.mean_ms < 1
                          ? "<1 ms"
                          : Math.round(r.mean_ms).toLocaleString() + " ms"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </>
  );
}
export function HarnessActivity() {
  const [data, setData] = useState<HarnessMetrics>();
  const [revision, reload] = useState(0);
  useEffect(() => {
    let active = true;
    setData(undefined);
    getHarnessMetrics()
      .then((d) => {
        if (active) setData(d);
      })
      .catch(() => {
        if (active) setData({ status: "unavailable" });
      });
    return () => {
      active = false;
    };
  }, [revision]);
  return (
    <Card className="harness-activity">
      <CardHeader>
        <h2>Harness activity</h2>
        <Button variant="ghost" onClick={() => reload((n) => n + 1)}>
          Refresh metrics
        </Button>
      </CardHeader>
      <CardBody>
        {data ? (
          <MetricsTable data={data} />
        ) : (
          <p role="status">Loading metrics…</p>
        )}
      </CardBody>
    </Card>
  );
}
