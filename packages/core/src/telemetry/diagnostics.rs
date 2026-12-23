//! Only reviewed codes cross the telemetry boundary. Never attach provider bodies or errors.
use super::{CANCELLED, FALLBACK, Operation, POLICY};
use crate::{ModelResult, ProviderErrorKind};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Cancelled,
    DeadlineExceeded,
    InvalidConfiguration,
    InvalidRequest,
    UnsupportedFeature,
    UnsupportedContent,
    Authentication,
    Permission,
    RateLimit,
    Timeout,
    Transport,
    Server,
    MalformedResponse,
    Refused,
    Truncated,
    GeminiUnknownPart,
    GeminiEmptyPart,
    GeminiFinishOther,
    GeminiMalformedFunctionCall,
    GeminiUnexpectedToolCall,
    QualificationMissing,
    QualificationMismatch,
    QualificationGuard,
    ToolUnknown,
    ToolDuplicate,
    ToolInvalid,
    ToolFailed,
    CallLimit,
    Unauthorized,
    Forbidden,
    StateConflict,
    RetryPending,
    ReconciliationRequired,
    InvalidStartupSettings,
    IdentityNotLinked,
    IdentityConflict,
    IdentityMismatch,
    RevisionOverflow,
    InstallationMismatch,
    OperationFailed,
    HttpClient,
    HttpServer,
}
impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::DeadlineExceeded => "deadline_exceeded",
            Self::InvalidConfiguration => "invalid_configuration",
            Self::InvalidRequest => "invalid_request",
            Self::UnsupportedFeature => "unsupported_feature",
            Self::UnsupportedContent => "unsupported_content",
            Self::Authentication => "authentication",
            Self::Permission => "permission",
            Self::RateLimit => "rate_limit",
            Self::Timeout => "timeout",
            Self::Transport => "transport",
            Self::Server => "server",
            Self::MalformedResponse => "malformed_response",
            Self::Refused => "refused",
            Self::Truncated => "truncated",
            Self::GeminiUnknownPart => "gemini_unknown_part",
            Self::GeminiEmptyPart => "gemini_empty_part",
            Self::GeminiFinishOther => "gemini_finish_other",
            Self::GeminiMalformedFunctionCall => "gemini_malformed_function_call",
            Self::GeminiUnexpectedToolCall => "gemini_unexpected_tool_call",
            Self::QualificationMissing => "qualification_missing",
            Self::QualificationMismatch => "qualification_mismatch",
            Self::QualificationGuard => "qualification_guard",
            Self::ToolUnknown => "tool_unknown",
            Self::ToolDuplicate => "tool_duplicate",
            Self::ToolInvalid => "tool_invalid",
            Self::ToolFailed => "tool_failed",
            Self::CallLimit => "call_limit",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::StateConflict => "state_conflict",
            Self::RetryPending => "retry_pending",
            Self::ReconciliationRequired => "reconciliation_required",
            Self::InvalidStartupSettings => "invalid_startup_settings",
            Self::IdentityNotLinked => "identity_not_linked",
            Self::IdentityConflict => "identity_conflict",
            Self::IdentityMismatch => "identity_mismatch",
            Self::RevisionOverflow => "revision_overflow",
            Self::InstallationMismatch => "installation_mismatch",
            Self::OperationFailed => "operation_failed",
            Self::HttpClient => "http_client",
            Self::HttpServer => "http_server",
        }
    }
    pub fn from_error(error: &crate::Error) -> Self {
        match super::failure_reason(error) {
            "unauthorized" => Self::Unauthorized,
            "forbidden" => Self::Forbidden,
            "state_conflict" => Self::StateConflict,
            "retry_pending" => Self::RetryPending,
            "reconciliation_required" => Self::ReconciliationRequired,
            "invalid_startup_settings" => Self::InvalidStartupSettings,
            "identity_not_linked" => Self::IdentityNotLinked,
            "identity_conflict" => Self::IdentityConflict,
            "identity_mismatch" => Self::IdentityMismatch,
            "revision_overflow" => Self::RevisionOverflow,
            "installation_mismatch" => Self::InstallationMismatch,

            _ => Self::OperationFailed,
        }
    }
}
impl From<ProviderErrorKind> for Reason {
    fn from(kind: ProviderErrorKind) -> Self {
        match kind {
            ProviderErrorKind::Cancelled => Self::Cancelled,
            ProviderErrorKind::DeadlineExceeded => Self::DeadlineExceeded,
            ProviderErrorKind::InvalidConfiguration => Self::InvalidConfiguration,
            ProviderErrorKind::InvalidRequest => Self::InvalidRequest,
            ProviderErrorKind::UnsupportedFeature => Self::UnsupportedFeature,
            ProviderErrorKind::UnsupportedContent => Self::UnsupportedContent,
            ProviderErrorKind::Authentication => Self::Authentication,
            ProviderErrorKind::Permission => Self::Permission,
            ProviderErrorKind::RateLimit => Self::RateLimit,
            ProviderErrorKind::Timeout => Self::Timeout,
            ProviderErrorKind::Transport => Self::Transport,
            ProviderErrorKind::Server => Self::Server,
            ProviderErrorKind::MalformedResponse => Self::MalformedResponse,
            ProviderErrorKind::Refused => Self::Refused,
            ProviderErrorKind::Truncated => Self::Truncated,
        }
    }
}

pub fn policy_fallback(reason: Reason) {
    let mut policy = Operation::start(POLICY);
    policy.outcome(FALLBACK);
    policy.reason(reason);
}

pub fn observe_model<T>(
    name: &'static str,
    f: impl FnOnce(&mut Operation) -> ModelResult<T>,
) -> ModelResult<T> {
    let mut op = Operation::start(name);
    let _scope = op.enter_context();
    let result = f(&mut op);
    match &result {
        Ok(_) => op.success(),
        Err(e) => {
            if e.kind == ProviderErrorKind::Cancelled {
                op.outcome(CANCELLED);
            }
            op.reason.get_or_insert(e.kind.into());
        }
    }
    result
}
