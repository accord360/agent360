import { Button, Card, CardBody, CardHeader } from "@accord360/ui";
import { useState } from "react";
import { api } from "../../api";
import "../source/SettingsComparison.css";

type Difference = {
  id: string;
  key: string;
  origin: string;
  base: number | null;
  existing: unknown;
  reviewed: unknown;
};
export type Deployment = {
  ticket: string;
  repository: string;
  root: string;
  branch: string;
  commit: string;
  active: string | null;
  artifact: string;
  settings: string;
  workspace: { tenant: string; project: string; environment: string };
  comparison: null | {
    generation: number | null;
    hidden: number;
    differences: Difference[];
  };
};
export function DeploymentReview({
  plan,
  busy,
  activate,
}: {
  plan: Deployment;
  busy: boolean;
  activate: (ids: string[]) => void;
}) {
  const [ids, choose] = useState<string[]>([]);
  const changes = plan.comparison?.differences ?? [];
  return (
    <section className="settings-stages" aria-label="Review Git deployment">
      <h3>
        {plan.repository} · {plan.branch} · {plan.root}
      </h3>
      <p>
        {plan.workspace.tenant} / {plan.workspace.project} /{" "}
        {plan.workspace.environment}
      </p>
      <p>
        Current commit <code>{plan.active ?? "No Git deployment"}</code>
      </p>
      <p>
        Candidate <code>{plan.commit}</code>
      </p>
      <details>
        <summary>Build and settings fingerprints</summary>
        <p>
          Artifact <code>{plan.artifact}</code>
        </p>
        <p>
          Settings <code>{plan.settings}</code>
        </p>
      </details>
      {plan.comparison && (
        <p>
          Switch this project to Git authority. Existing history stays
          available. Direct database publication and restore will be blocked.
        </p>
      )}
      {!!plan.comparison?.hidden && (
        <p role="alert">
          Some differences are outside your access. An authorized operator must
          resolve them before deployment.
        </p>
      )}
      {changes.length > 0 && (
        <>
          <p>
            Copy values you want to keep into a source review, then refresh
            after the new build. Discard selects the Git value for this
            deployment.
          </p>
          <div className="settings-table">
            <table>
              <thead>
                <tr>
                  <th>Component</th>
                  <th>Existing</th>
                  <th>Git</th>
                  <th>Decision</th>
                </tr>
              </thead>
              <tbody>
                {changes.map((item) => (
                  <tr key={item.id}>
                    <th scope="row">
                      {item.key}
                      <small>
                        {item.origin} · generation {item.base ?? "unknown"}
                      </small>
                    </th>
                    <td>
                      <code>{JSON.stringify(item.existing)}</code>
                    </td>
                    <td>
                      <code>{JSON.stringify(item.reviewed)}</code>
                    </td>
                    <td>
                      <label>
                        <input
                          type="checkbox"
                          disabled={busy}
                          checked={ids.includes(item.id)}
                          onChange={(e) =>
                            choose(
                              e.target.checked
                                ? [...ids, item.id]
                                : ids.filter((id) => id !== item.id),
                            )
                          }
                        />{" "}
                        Discard {item.origin}
                      </label>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
      <Button
        disabled={
          busy || !!plan.comparison?.hidden || ids.length !== changes.length
        }
        onClick={() => activate(ids)}
      >
        Activate {plan.commit.slice(0, 10)}
      </Button>
    </section>
  );
}
export function DeploymentPanel() {
  const [plan, set] = useState<Deployment>();
  const [busy, wait] = useState(false);
  const [message, notice] = useState("");
  async function review() {
    wait(true);
    notice("");
    set(undefined);
    try {
      set(await api<Deployment>({ action: "release-plan" }));
    } catch {
      notice(
        "No verified candidate is available. Check deployment access and build readiness.",
      );
    } finally {
      wait(false);
    }
  }
  async function activate(discard: string[]) {
    if (!plan) return;
    wait(true);
    try {
      const result = await api<{ generation: number; commit: string }>({
        action: "release-activate",
        config: { ticket: plan.ticket, discard },
      });
      notice(
        `Activated ${result.commit.slice(0, 10)} at generation ${result.generation}. Refresh to inspect the serving worker.`,
      );
    } catch {
      notice(
        "Activation could not be confirmed. Refresh and check the active release before retrying.",
      );
    } finally {
      set(undefined);
      wait(false);
    }
  }
  return (
    <Card>
      <CardHeader>Reviewed Git deployment</CardHeader>
      <CardBody>
        <Button disabled={busy} onClick={review}>
          {plan ? "Refresh comparison" : "Review candidate"}
        </Button>
        {message && <p role="status">{message}</p>}
        {plan && (
          <DeploymentReview
            key={plan.ticket}
            plan={plan}
            busy={busy}
            activate={activate}
          />
        )}
      </CardBody>
    </Card>
  );
}
