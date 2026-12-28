import { useEffect, useState } from "react";
import { Button } from "@accord360/ui";
import { api } from "../../api";

const stages = {
  waiting: "Waiting for a matching, verified DM from Slack.",
  verifying_member: "DM received. Checking the sender’s member link.",
  unlinked: "DM received. This Slack member isn’t linked to the application. Have an operator verify and link the sender in this workspace, then start a new check.",
  identity_unavailable: "DM received. The harness couldn’t verify the member link. Check the harness identity store.",
  rejected: "DM received. The harness couldn’t admit it to the workflow. Check the binding, access policy and harness logs.",
  queue_unavailable: "The run was admitted but the Slack queue write failed. Inspect Runs & traces before retrying.",
  received: "DM received. Waiting for the agent’s reply.",
  approval: "The agent needs approval. Check Runs & traces.",
  failed: "The run failed or was cancelled. Inspect it in Runs & traces.",
  unconfirmed: "Slack delivery is unconfirmed. Check Slack and the run before sending anything again.",
  no_reply: "The run finished without a reply. Check the agent’s reply step.",
  delivered: "Slack accepted the agent’s reply. Open the DM thread to read it.",
  expired: "The check expired or was replaced. Start a new check to try again.",
};
type Stage = keyof typeof stages;
type Test = {
  prompt: string;
  team: string;
  user: string;
  check_id: string;
  transport: "http" | "socket";
  callback?: string | null;
};

export function SlackAgentCheck({
  agent, surface, generation, blocked,
}: {
  agent: string;
  surface: string;
  generation: number;
  blocked: boolean;
}) {
  const [test, setTest] = useState<Test>();
  const [stage, setStage] = useState<Stage>("waiting");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [copy, setCopy] = useState("");
  const [delayed, setDelayed] = useState(false);
  const watching = ["waiting", "verifying_member", "received", "approval", "unconfirmed"].includes(stage);

  useEffect(() => {
    if (!test || stage !== "waiting") return;
    const timer = setTimeout(() => setDelayed(true), 15000);
    return () => clearTimeout(timer);
  }, [test, stage]);

  async function begin() {
    setLoading(true);
    setError("");
    setCopy("");
    try {
      const next = await api<Test>({
        action: "agent-surface", key: agent, id: surface, base: generation,
        config: { action: "begin-dm" },
      });
      setDelayed(false);
      setStage("waiting");
      setTest(next);
    } catch {
      setError("Could not start the check. Refresh the connection and try again.");
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    if (!test || !watching || error) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    const check = async () => {
      try {
        const next = await api<{ stage: Stage }>({
          action: "agent-surface", key: agent, id: surface, base: generation,
          config: { action: "watch-dm", check_id: test.check_id },
        });
        if (!active) return;
        setStage(next.stage);
        timer = setTimeout(check, 3000);
      } catch {
        if (active) setError("Could not refresh the check. Reconnect to the harness or retry.");
      }
    };
    timer = setTimeout(check, 2000);
    return () => { active = false; clearTimeout(timer); };
  }, [agent, surface, generation, test, watching, error]);

  return (
    <div className="setup-step">
      <div className="setup-line">
        <strong>Live agent test</strong>
        {test && watching ? (
          <Button type="button" size="sm" variant="secondary"
            onClick={() => { setTest(undefined); setError(""); }}>Stop watching</Button>
        ) : (
          <Button type="button" size="sm" loading={loading} disabled={loading || blocked}
            onClick={begin}>Test agent in Slack</Button>
        )}
      </div>
      {!test && <p>Check the full message path with a DM from a linked Slack member.
        Only sending the DM starts a real run, which can use tools and incur model costs.</p>}
      {test && (
        <>
          {stage === "waiting" && (
            <>
              <p>Send this exact message once to the bot in workspace <code>{test.team}</code> within
                five minutes. This runs the published workflow and may use paid models and tools.</p>
              <div className="setup-value"><pre>{test.prompt}</pre></div>
            </>
          )}
          <div className="setup-line">
            {stage === "waiting" && (
              <Button type="button" size="sm" variant="secondary" onClick={async () => {
                try {
                  await navigator.clipboard.writeText(test.prompt);
                  setCopy("Copied");
                } catch {
                  setCopy("Select and copy the message above.");
                }
              }}>Copy test message</Button>
            )}
            <a href={"slack://user?team=" + encodeURIComponent(test.team) + "&id=" + encodeURIComponent(test.user)}>
              Open DM with {test.user} ↗
            </a>
            {stage === "waiting" && copy && <small role="status">{copy}</small>}
          </div>
          <p role="status">{stages[stage]}</p>
          {delayed && (stage === "waiting" || stage === "expired") && (
            <div className="setup-step">
              <strong>Already sent the DM?</strong>
              {test.transport === "socket" ? (
                <p>Check that Socket Mode is enabled on this app, the harness received a Socket Mode
                  hello and another client isn’t consuming the events.</p>
              ) : (
                <>
                  <p>Check the public tunnel and the verified Events request URL in Slack. If you use
                    the bundled ngrok tunnel, make sure the ngrok service is running.</p>
                  {test.callback && <div className="setup-value"><pre>{test.callback}</pre></div>}
                  <p>Check that the signing secret belongs to this app and Socket Mode is off.</p>
                </>
              )}
              <p>Confirm the app subscribes to <code>message.im</code> and is installed in workspace{" "}
                <code>{test.team}</code>. A successful bot token check alone doesn’t verify incoming events.</p>
            </div>
          )}
        </>
      )}
      {error && (
        <div className="setup-line">
          <span role="alert">{error}</span>
          {test && watching && <Button type="button" size="sm" variant="secondary"
            onClick={() => setError("")}>Retry</Button>}
        </div>
      )}
    </div>
  );
}
