//! Immutable execution evidence. No source content or resolved connection values.
use super::{Workspace, drift, hex};
use crate::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{io::Read, sync::OnceLock};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildState {
    Clean,
    Dirty {
        staged: bool,
        unstaged: bool,
        untracked: bool,
    },
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub commit: Option<String>,
    pub state: BuildState,
}
impl Evidence {
    pub fn parse(value: &str) -> Self {
        let Some((commit, flags)) = value.split_once(':') else {
            return Self::default();
        };
        if !(hex(commit, 40) || hex(commit, 64)) {
            return Self::default();
        }
        let state = match flags.as_bytes() {
            b"000" => BuildState::Clean,
            [a, b, c] if flags.bytes().all(|v| matches!(v, b'0' | b'1')) => BuildState::Dirty {
                staged: *a == b'1',
                unstaged: *b == b'1',
                untracked: *c == b'1',
            },
            _ => BuildState::Unknown,
        };
        Self {
            commit: Some(commit.into()),
            state,
        }
    }
    pub fn require_clean(&self, build: &super::Build) -> Result<()> {
        build.validate()?;
        if self.state != BuildState::Clean || self.commit.as_ref() != Some(&build.commit) {
            return Err(drift());
        }
        Ok(())
    }
}

/// Hash the executable once at startup, independently of the source index.
pub fn executable_digest() -> Result<String> {
    static DIGEST: OnceLock<Option<String>> = OnceLock::new();
    DIGEST
        .get_or_init(|| {
            #[cfg(target_os = "linux")]
            let path = "/proc/self/exe";
            #[cfg(not(target_os = "linux"))]
            let path = std::env::current_exe().ok()?;
            let mut file = std::fs::File::open(path).ok()?;
            let mut hash = Sha256::new();
            let mut buf = [0u8; 65536];
            loop {
                let n = file.read(&mut buf).ok()?;
                if n == 0 {
                    break;
                }
                hash.update(&buf[..n]);
            }
            use std::fmt::Write;
            let mut digest = String::new();
            for b in hash.finalize() {
                write!(digest, "{b:02x}").ok()?
            }
            Some(digest)
        })
        .clone()
        .ok_or_else(drift)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunPin {
    pub workspace: Workspace,
    pub application: String,
    pub release_id: String,
    pub generation: i64,
    pub repository: Option<String>,
    pub root: Option<String>,
    pub evidence: Evidence,
    pub artifact: String,
    pub settings: String,
    pub configuration: String,
    pub manifest: String,
    pub reviewed: bool,
}

impl RunPin {
    /// Export a scoped digest instead of a caller-selected run ID or repository data.
    pub fn execution_id(&self, run: &str) -> Result<String> {
        super::digest(&(
            &self.workspace,
            &self.application,
            &self.release_id,
            &self.manifest,
            run,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::super::checkout::capture;
    use super::*;
    use std::{fs, process::Command};
    #[test]
    fn build_is_not_a_live_checkout() {
        let root = std::env::temp_dir().join(format!(
            "build-evidence-{}-{}",
            std::process::id(),
            crate::unix_time_ms()
        ));
        fs::create_dir(&root).unwrap();
        let git = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .current_dir(&root)
                    .args([
                        "-c",
                        "user.name=Fixture",
                        "-c",
                        "user.email=test@example.invalid",
                        "-c",
                        "commit.gpgsign=false",
                        "-c",
                        "core.hooksPath=/dev/null"
                    ])
                    .args(args)
                    .output()
                    .unwrap()
                    .status
                    .success()
            )
        };
        let read = || Evidence::parse(&capture(&root, &["packages", "Cargo.lock"]));
        assert_eq!(read(), Evidence::default());
        git(&["init"]);
        fs::create_dir(root.join("packages")).unwrap();
        let write = |name: &str, v: &str| fs::write(root.join(name), v).unwrap();
        write("Cargo.lock", "first");
        write("packages/lib.rs", "first");
        git(&["add", "."]);
        git(&["commit", "-m", "first"]);
        let first = read();
        let build = super::super::Build {
            application: "test".into(),
            repository: "sample".into(),
            root: ".".into(),
            commit: first.commit.clone().unwrap(),
            artifact: executable_digest().unwrap(),
        };
        first.require_clean(&build).unwrap();
        write("Cargo.lock", "second");
        git(&["add", "Cargo.lock"]);
        write("packages/lib.rs", "second");
        write("packages/untracked.rs", "test");
        let dirty = read();
        assert_eq!(
            dirty.state,
            BuildState::Dirty {
                staged: true,
                unstaged: true,
                untracked: true
            }
        );
        assert!(dirty.require_clean(&build).is_err());
        assert!(Evidence::default().require_clean(&build).is_err());
        git(&["add", "."]);
        git(&["commit", "-m", "second"]);
        assert!(read().require_clean(&build).is_err());
        first.require_clean(&build).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}
