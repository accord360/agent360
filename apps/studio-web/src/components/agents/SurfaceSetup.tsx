import { useEffect, useRef, useState } from "react";
import { Button, NativeSelect, NativeSelectOption, StatusBadge, TextField } from "@accord360/ui";
import { api, type Config } from "../../api";
import { SlackAgentCheck } from "./SlackAgentCheck";
import "./SurfaceSetup.css";

type Props = {
  agent: string;
  surface: string;
  generation: number;
  blocked: boolean;
};
type Mode = "http" | "socket";
type Connection = {
  enabled: boolean;
  ready: boolean;
  can_test: boolean;
};
type Web = Connection & { kind: "web"; endpoint: string; stream: string };
type Slack = Connection & {
  kind: "slack";
  can_save: boolean;
  transport: Mode | null;
  host_mode: Mode | null;
  origin: string | null;
  saved_mode: Mode | null;
  saved_origin: string | null;
  revision: string;
  pending: boolean;
  manifest?: object;
  team?: string;
  user?: string;
};
type View = Web | Slack;
type Identity = { team: string; user: string };

function query({ agent, surface, generation }: Omit<Props, "blocked">, config: Config) {
  return api<View>({
    action: "agent-surface", key: agent, id: surface, base: generation, config,
  });
}

function CopyValue({ label, value }: { label: string; value: string }) {
  const [feedback, setFeedback] = useState("");
  return (
    <div className="setup-value">
      <div className="setup-line">
        <strong>{label}</strong>
        <Button type="button" variant="ghost" size="sm" onClick={async () => {
          try {
            await navigator.clipboard.writeText(value);
            setFeedback("Copied");
          } catch {
            setFeedback("Select the text below to copy it.");
          }
        }}>Copy {label.toLowerCase()}</Button>
        {feedback && <small role="status">{feedback}</small>}
      </div>
      <pre>{value}</pre>
    </div>
  );
}

function modeName(mode: Mode) {
  return mode === "http" ? "HTTP Events" : "Socket Mode";
}

export function SurfaceSetup(props: Props) {
  const { agent, surface, generation, blocked } = props;
  const [view, setView] = useState<View>();
  const [error, setError] = useState("");
  const [result, setResult] = useState("");
  const [busy, setBusy] = useState("");
  const [retry, setRetry] = useState(0);
  const [mode, setMode] = useState<Mode>("http");
  const [origin, setOrigin] = useState("");
  const [manifest, setManifest] = useState("");
  const [verified, setVerified] = useState<Identity>();
  const [replacing, setReplacing] = useState(false);
  const form = useRef<HTMLFormElement>(null);

  useEffect(() => {
    let current = true;
    setError("");
    query({ agent, surface, generation }, { action: "details" })
      .then((info) => {
        if (!current) return;
        if (info.kind === "slack") {
          setMode(info.saved_mode ?? info.transport ?? info.host_mode ?? "http");
          setOrigin(info.saved_origin ?? info.origin ?? "");
        }
        setView(info);
      })
      .catch((e) => {
        if (current) setError(e instanceof Error ? e.message : "Connection unavailable.");
      });
    return () => { current = false; };
  }, [agent, surface, generation, retry]);

  if (!view) return error ? (
    <div className="setup-line">
      <span role="alert">{error}</span>
      <Button variant="secondary" size="sm" onClick={() => setRetry(retry + 1)}>Retry</Button>
    </div>
  ) : <small role="status">Loading connection…</small>;

  const socket = mode === "socket";
  const disabled = !!busy || blocked;
  const missingOrigin = !socket && !origin.trim();
  function invalidate() {
    setVerified(undefined);
    setError("");
  }
  async function perform(action: "test" | "manifest" | "verify" | "save") {
    if (!view || disabled) return;
    const config: Config = { action };
    if (action !== "test") {
      config.mode = mode;
      config.origin = origin.trim();
    }
    if (action === "verify" || action === "save") {
      if (!form.current || view.kind !== "slack" || !view.can_save) return;
      if (!form.current.reportValidity()) return;
      const fields = new FormData(form.current);
      config.bot_token = fields.get("bot_token");
      config.secret = fields.get("secret");
      if (action === "save") {
        if (!verified) return;
        Object.assign(config, verified, { revision: view.revision });
      }
    }
    setBusy(action);
    setError("");
    setResult("");
    try {
      const response = await query(props, config);
      if (action === "test") {
        setResult(!response.ready ? "The published route is inactive." :
          response.kind === "web"
            ? "The published Web route is ready. No user token or model was tested."
            : "Slack verified the active bot " + response.user + " in workspace " + response.team + ".");
      } else if (response.kind === "slack" && view.kind === "slack") {
        if (action === "manifest") {
          setManifest(JSON.stringify(response.manifest, null, 2));
        } else if (action === "verify") {
          if (response.revision !== view.revision || !response.team || !response.user)
            throw Error("The connection changed. Close setup and reopen it.");
          setVerified({ team: response.team, user: response.user });
        } else {
          setView(response);
          form.current?.reset();
          setVerified(undefined);
          setReplacing(false);
        }
      }
    } catch (e) {
      if (action === "verify" || action === "save") setVerified(undefined);
      setError(e instanceof Error ? e.message : "Connection unavailable.");
    } finally {
      setBusy("");
    }
  }
  return (
    <section className="surface-setup" aria-label={view.kind === "web" ? "Web setup" : "Slack setup"}>
      <div className="setup-line">
        <strong>{view.kind === "web" ? "Web" : "Slack"} connection</strong>
        <StatusBadge tone={view.ready ? "success" : "neutral"}>
          {!view.enabled ? "Route inactive" : !view.ready ? "Setup required" :
            view.kind === "slack" && view.transport ? modeName(view.transport) : "Ready"}
        </StatusBadge>
        {view.can_test && (
          <Button type="button" variant="secondary" size="sm"
            disabled={disabled || !view.ready} loading={busy === "test"}
            onClick={() => perform("test")}>Test connection</Button>
        )}
      </div>
      {!view.enabled && <p>Enable the binding and register an inbound message workflow for this agent.</p>}
      {blocked && <p>Finish your other changes before configuring this connection.</p>}
      {view.kind === "web" ? (
        <>
          <p>Use the host’s API authentication for both POST endpoints. Keep API credentials on your server.
            Web needs no Slack app or separate manifest.</p>
          {result && <p role="status">{result}</p>}
          {error && <p role="alert">{error}</p>}
          <CopyValue label="Chat endpoint" value={view.endpoint} />
          <CopyValue label="Streaming endpoint" value={view.stream} />
        </>
      ) : (
        <>
          <p>
            {view.transport
              ? view.pending ? "Tests use the running bot until restart. " :
                view.revision ? "Using credentials saved in Studio. " : "Using host credentials. "
              : "No live Slack transport is running. "}
            Test connection checks bot identity without sending a message.
          </p>
          {view.pending && view.saved_mode && (
            <p className="setup-note" role="status">
              Saved for {modeName(view.saved_mode)}. {view.host_mode === view.saved_mode
                ? "Restart the harness to apply."
                : "Set the host Slack mode to " + view.saved_mode + " and recreate the harness."}
            </p>
          )}
          {result && <p role="status">{result}</p>}
          {error && <p role="alert">{error}</p>}
          {view.can_test && view.ready && (
            <SlackAgentCheck {...props} blocked={disabled} />
          )}
          <div className="setup-step">
            <strong>1. Configure the Slack app</strong>
            <div className="setup-fields">
              <label>Transport
                <NativeSelect value={mode} disabled={disabled} onChange={(e) => {
                  invalidate();
                  setMode(e.target.value as Mode);
                  setManifest("");
                  form.current?.reset();
                }}>
                  <NativeSelectOption value="http">HTTP Events</NativeSelectOption>
                  <NativeSelectOption value="socket">Socket Mode</NativeSelectOption>
                </NativeSelect>
              </label>
              <label>Public HTTPS origin{socket && " (optional)"}
                <TextField type="url" value={origin} maxLength={1024} disabled={disabled}
                  placeholder="https://events.example.com"
                  onChange={(e) => { invalidate(); setOrigin(e.target.value); setManifest(""); }} />
              </label>
            </div>
            <p>{socket ? "Socket Mode receives events over an outbound connection. Add an origin for HTTPS callbacks."
              : "Use the public origin that forwards Slack callbacks to the harness. Leave out the path."}</p>
            <div className="setup-line">
              <Button type="button" size="sm" variant="secondary" disabled={disabled || missingOrigin}
                loading={busy === "manifest"} onClick={() => perform("manifest")}>Preview manifest</Button>
              <a href="https://api.slack.com/apps" target="_blank" rel="noopener noreferrer">Open Slack apps ↗</a>
            </div>
            {manifest && (
              <>
                <CopyValue label="Manifest" value={manifest} />
                <p>Create an app from this manifest or review the changes in your existing app’s App Manifest.
                  Install the app in your workspace and reinstall after changing scopes.</p>
              </>
            )}
          </div>
          <div className="setup-step">
            <strong>2. Connect the installation</strong>
            {view.can_save && view.saved_mode && (
              <div className="setup-line">
                <StatusBadge tone="success">Encrypted on harness</StatusBadge>
                <span>Bot token and {view.saved_mode === "socket" ? "app-level token" : "signing secret"} saved</span>
                <Button type="button" size="sm" variant="secondary" disabled={disabled}
                  onClick={() => { invalidate(); setReplacing(!replacing); }}>
                  {replacing ? "Cancel replacement" : "Replace credentials"}
                </Button>
              </div>
            )}
            {!view.can_save ? (
              <p>Credential setup needs a local, private Studio connection, full operator access and a
                Slack connection declared by the host for this agent. Otherwise manage secrets on the host.</p>
            ) : (!view.saved_mode || replacing) && (
              <form ref={form} autoComplete="off" onChange={invalidate}
                onSubmit={(event) => { event.preventDefault(); void perform("verify"); }}>
                <p>Use the bot token from OAuth &amp; Permissions and {socket
                  ? "an app-level token with connections:write."
                  : "the signing secret from Basic Information."} Leave app configuration tokens out.</p>
                <div className="setup-fields">
                  <label>Bot token
                    <TextField type="password" name="bot_token" autoComplete="new-password"
                      placeholder="xoxb-…" maxLength={4096} required disabled={disabled} />
                  </label>
                  <label>{socket ? "App-level token" : "Signing secret"}
                    <TextField type="password" name="secret" autoComplete="new-password"
                      placeholder={socket ? "xapp-…" : "Signing secret"} required
                      maxLength={4096} disabled={disabled} />
                  </label>
                </div>
                <p>Verification calls Slack auth.test with the bot token. The {socket ? "app token" : "signing secret"} is
                  checked for format only. Saving replaces this agent’s local credentials in encrypted storage.
                  The harness keeps the key in a separate private volume.</p>
                {verified && (
                  <p role="status" className="setup-note">
                    Confirm workspace <code>{verified.team}</code> and bot <code>{verified.user}</code> before saving.
                  </p>
                )}
                <div className="setup-line">
                  <Button type="submit" size="sm" variant={verified ? "secondary" : undefined}
                    loading={busy === "verify"} disabled={disabled || missingOrigin}>Verify bot</Button>
                  {verified && (
                    <Button type="button" size="sm" disabled={disabled} loading={busy === "save"}
                      onClick={() => perform("save")}>Save credentials</Button>
                  )}
                </div>
              </form>
            )}
          </div>
          <div className="setup-step">
            <strong>3. Confirm delivery</strong>
            <p>After the harness loads the credentials, test the connection above. {socket
              ? "Check that Socket Mode connects."
              : "Verify the Events request URL in Slack."} Choose <strong>Test agent in Slack</strong> and send the generated DM
              from a linked member to confirm the reply.</p>
          </div>
        </>
      )}
    </section>
  );
}
