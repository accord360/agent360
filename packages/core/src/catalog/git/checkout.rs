//! Build scripts may include this file directly without a runtime dependency.
use std::{path::Path, process::Command};

/// Only a full object ID and flag names can leave the builder.
pub fn capture(root: &Path, inputs: &[&str]) -> String {
    let git = |args: &[&str], paths: &[&str]| {
        let output = Command::new("git")
            .current_dir(root)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .args(args)
            .args(paths)
            .output()
            .ok()?;
        output.status.success().then_some(output.stdout)
    };
    let head = || {
        String::from_utf8(git(&["rev-parse", "--verify", "HEAD^{commit}"], &[])?)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    let Some(commit) = head() else {
        return "unknown".into();
    };
    let unknown = format!("{commit}:unknown");
    if inputs.is_empty() || git(&["rev-parse", "--show-prefix"], &[]).as_deref() != Some(b"\n") {
        return unknown;
    }
    let status = || {
        git(
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=all",
                "--no-renames",
                "--ignore-submodules=none",
                "--",
            ],
            inputs,
        )
    };
    let Some(raw) = status() else { return unknown };
    if head().as_ref() != Some(&commit) || status().as_ref() != Some(&raw) {
        return unknown;
    }
    let mut flags = [false; 3];
    for row in raw.split(|&c| c == 0).filter(|r| !r.is_empty()) {
        if row.len() < 4 || row[2] != b' ' {
            return unknown;
        }
        if row.starts_with(b"?? ") {
            flags[2] = true
        } else {
            flags[0] |= row[0] != b' ';
            flags[1] |= row[1] != b' ';
        }
    }
    format!(
        "{commit}:{}{}{}",
        u8::from(flags[0]),
        u8::from(flags[1]),
        u8::from(flags[2])
    )
}
