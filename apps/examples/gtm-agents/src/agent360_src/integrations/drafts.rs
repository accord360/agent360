use crate::agent360_src::workspaces::draft_files::{COUNT, DRAFT, DRAFT_LIMIT};
use agent360_sdk::{Error, Result};
pub(crate) fn count_draft(
    draft: &str,
    files: &agent360_sdk::mounted::FileApi<'_>,
    sandbox: agent360_sdk::AgentSandbox<'_>,
) -> Result<String> {
    if draft.trim().is_empty() || draft.len() > DRAFT_LIMIT {
        return Err(Error("Provide a nonblank draft up to 16 KiB".into()));
    }
    files.write_file("stage-draft", DRAFT, draft, |patch| {
        patch.target() == DRAFT
            && patch.base().is_none()
            && patch.proposed() == Some(draft.as_bytes())
    })?;
    let result = sandbox.execute_command(agent360_sdk::mounted::Call::new(COUNT, COUNT))?;
    let count = std::str::from_utf8(&result.stdout)
        .ok()
        .and_then(|text| text.split_whitespace().next()?.parse::<usize>().ok())
        .filter(|_| result.exit == 0)
        .ok_or_else(|| Error("draft word count failed".into()))?;
    Ok(format!("Word count: {count}"))
}
