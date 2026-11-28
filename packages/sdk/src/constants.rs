pub(crate) const PYTHON_RUNNER: &str = include_str!("../python/runner.py");
pub(crate) const MAX_PROCESS_BYTES: u64 = 1_048_576;
pub(crate) const PROCESS_POLL_MS: u64 = 5;
pub(crate) const CONVERSATION_SCOPE: &str = "conversations";
pub(crate) const EVENT_SCOPE: &str = "event_delivery";
pub(crate) const MEMORY_SCOPE: &str = "agent_memory";
pub(crate) const USERS_SCOPE: &str = "runtime_users";
pub(crate) const SURFACE_USERS_SCOPE: &str = "surface_users";
pub(crate) const SURFACE_MAPPING_SCOPE: &str = "surface_mapping";
pub(crate) const ROUTER_SCOPE: &str = "agent_router_decisions";
pub(crate) const SCHEDULE_SCOPE: &str = "schedule_cursor";
pub(crate) const MAX_CRON_CATCHUP: usize = 1000;
pub(crate) const MAX_DELEGATION_DEPTH: usize = 16;

pub(crate) const MAX_RECOVERY_BATCH: usize = 1000;

pub(crate) const DEFAULT_USER_MESSAGE_TRIGGER: &str = "user-message";
