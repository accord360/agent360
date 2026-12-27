use agent360_sdk::{Error, Result, WorkspaceRuntime};
pub(crate) const DRAFT_FILES: &str = "draft-files";
pub(crate) const DRAFT_CHECKS: &str = "draft-checks";
pub(crate) const COUNT: &str = "word-count";
pub(crate) const DRAFT_MOUNT: &str = "/drafts";
pub(crate) const DRAFT: &str = "/drafts/draft.txt";
pub(crate) const DRAFT_LIMIT: usize = 16 * 1024;

#[cfg(unix)]
pub(crate) fn bind_counter(runtime: WorkspaceRuntime) -> Result<WorkspaceRuntime> {
    use agent360_sdk::mounted::{Argument, CommandTemplate};
    let home = std::env::var_os("HOME")
        .ok_or_else(|| Error("word-count requires a private home directory".into()))?;
    let state = std::path::PathBuf::from(home).join(".agent360-gtm-drafts");
    let program = std::fs::canonicalize("/usr/bin/wc")
        .map_err(|_| Error("word-count requires /usr/bin/wc".into()))?;
    let template = CommandTemplate::pin(
        &program,
        vec![
            Argument::Literal("-w".into()),
            Argument::Literal("draft.txt".into()),
        ],
    )?;
    runtime.trusted_local(&state, [(COUNT.into(), template)].into(), |call, _| {
        call.command == COUNT
            && call.operation == COUNT
            && call.arguments.is_empty()
            && call.stdin.is_empty()
    })
}
#[cfg(not(unix))]
pub(crate) fn bind_counter(_: WorkspaceRuntime) -> Result<WorkspaceRuntime> {
    Err(Error("word-count requires a trusted Unix host".into()))
}
