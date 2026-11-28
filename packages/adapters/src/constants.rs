pub const CHAT_ROUTE: &str = "/v1/agents/{agent}/chat";
pub const CHAT_STREAM_ROUTE: &str = "/v1/agents/{agent}/chat/stream";
pub const WEBHOOK_ROUTE: &str = "/v1/webhooks/{trigger}";
pub const EVENTS_ROUTE: &str = "/v1/runs/{run}/events";
pub const MAX_HTTP_BODY: usize = 1_048_576;
pub const DEFAULT_MESSAGE_TRIGGER: &str = "user-message";
pub const DEFAULT_WEB_SURFACE: &str = "web";
pub const STREAM_STEP_EVENT: &str = "execution";
pub const STREAM_RESULT_EVENT: &str = "result";

pub const RUN_ROUTE: &str = "/v1/runs/{run}";

pub const STREAM_ERROR_EVENT: &str = "error";
pub const STREAM_POLL_MS: u64 = 10;

pub const HEALTH_ROUTE: &str = "/health";
pub const SLACK_ROUTE: &str = "/v1/slack/{surface}/agents/{agent}/events";
pub const SLACK_TIMESTAMP_HEADER: &str = "x-slack-request-timestamp";
pub const SLACK_SIGNATURE_HEADER: &str = "x-slack-signature";
pub const SLACK_SIGNATURE_PREFIX: &str = "v0=";
pub const SLACK_REPLAY_WINDOW_SECONDS: u64 = 300;
pub const SLACK_ACTION_ROUTE: &str = "/v1/slack/{surface}/interactivity";
pub const APPROVE_ACTION: &str = "agent360.approve";
pub const DENY_ACTION: &str = "agent360.deny";

pub const MAINTENANCE_SECONDS: u64 = 1;

pub(crate) const SLACK_SOCKET_OPEN: &str = "https://slack.com/api/apps.connections.open";
pub(crate) const SLACK_POST_MESSAGE: &str = "https://slack.com/api/chat.postMessage";
pub(crate) const SLACK_CONNECT_SECONDS: u64 = 10;
pub(crate) const SLACK_SOCKET_IDLE_SECONDS: u64 = 120;
pub(crate) const SLACK_STABLE_CONNECTION_SECONDS: u64 = 60;
pub(crate) const SLACK_MAX_RECONNECT_SECONDS: u64 = 30;
pub(crate) const SLACK_ACCEPT_MILLIS: u64 = 2400;
pub(crate) const SLACK_SOCKET_ACK_MILLIS: u64 = 400;
pub(crate) const SLACK_WORK_BATCH: usize = 32;
pub(crate) const SLACK_STORAGE_SCOPE: &str = "agent360.slack";
pub(crate) const SLACK_DEFAULT_RETRY_SECONDS: u64 = 30;
pub(crate) const SLACK_AUTH_TEST: &str = "https://slack.com/api/auth.test";
pub(crate) const SLACK_MAX_INFLIGHT: usize = 32;
pub(crate) const API_SHUTDOWN_SECONDS: u64 = 3;
pub const SLACK_MANIFEST_ROUTE: &str = "/v1/agents/{agent}/slack/manifest";
pub(crate) const SLACK_MANIFEST_NAME_LIMIT: usize = 35;
pub(crate) const SLACK_MANIFEST_DESCRIPTION_LIMIT: usize = 140;
pub(crate) const SLACK_CALLBACK_URL_LIMIT: usize = 3500;
pub(crate) const SLACK_DM_EVENT: &str = "message.im";
pub(crate) const SLACK_DM_HISTORY_SCOPE: &str = "im:history";
pub(crate) const SLACK_WRITE_SCOPE: &str = "chat:write";

pub(crate) const SLACK_BOT_TOKEN_ENV: &str = "BOT_TOKEN";
pub(crate) const SLACK_SIGNING_SECRET_ENV: &str = "SIGNING_SECRET";
pub(crate) const SLACK_APP_TOKEN_ENV: &str = "APP_TOKEN";
pub(crate) const SLACK_PUBLIC_BASE_URL_ENV: &str = "PUBLIC_BASE_URL";
