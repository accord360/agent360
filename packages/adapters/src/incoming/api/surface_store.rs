//! Private, opt-in credential files on the local harness. No paths from the browser.
use agent360_core::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::PathBuf};

pub(crate) type Slots = BTreeMap<String, Slot>;

#[derive(Clone)]
pub(crate) struct Slot {
    pub surface: String,
    pub host_mode: Option<&'static str>,
    pub active: Option<String>,
    file: PathBuf,
    key: PathBuf,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bundle {
    pub revision: String,
    pub mode: String,
    pub origin: String,
    pub team: String,
    pub user: String,
    pub bot_token: String,
    pub secret: String,
}

fn unavailable() -> Error {
    Error("Private surface settings unavailable".into())
}

impl Slot {
    pub fn new(
        root: PathBuf,
        keys: PathBuf,
        app: &str,
        agent: &str,
        surface: &str,
    ) -> Result<Self> {
        let key = serde_json::to_vec(&(app, agent, surface)).map_err(|_| unavailable())?;
        let id = u128::from_be_bytes(Sha256::digest(key)[..16].try_into().expect("digest prefix"));
        Ok(Self {
            file: root.join(format!("slack-{id:032x}.enc")),
            key: keys.join(format!("slack-{id:032x}.key")),
            surface: surface.into(),
            host_mode: None,
            active: None,
        })
    }

    #[cfg(unix)]
    fn check_directories(&self) -> Result<()> {
        use std::os::unix::fs::MetadataExt;
        let directory = |path: &std::path::Path| {
            let parent = path.parent().ok_or_else(unavailable)?;
            let meta = std::fs::symlink_metadata(parent).map_err(|_| unavailable())?;
            if !parent.is_absolute() || !meta.is_dir() || meta.mode() & 0o077 != 0 {
                return Err(unavailable());
            }
            Ok((meta.dev(), meta.ino()))
        };
        if directory(&self.key)? == directory(&self.file)? {
            return Err(unavailable());
        }
        Ok(())
    }

    #[cfg(unix)]
    fn private_file(path: &std::path::Path) -> Result<Option<Vec<u8>>> {
        use std::{fs, os::unix::fs::MetadataExt};
        let meta = match fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(unavailable()),
            Ok(m) => m,
        };
        if !meta.is_file() || meta.mode() & 0o077 != 0 || meta.len() > 32768 {
            return Err(unavailable());
        }
        fs::read(path).map(Some).map_err(|_| unavailable())
    }

    #[cfg(unix)]
    fn cipher(&self, create: bool) -> Result<ring::aead::LessSafeKey> {
        use ring::aead::{AES_256_GCM, LessSafeKey, UnboundKey};
        use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};
        let bytes = match Self::private_file(&self.key)? {
            Some(bytes) => bytes,
            None if create => {
                // The per-slot file lock is held. Never replace a key during rotation.
                let mut bytes = vec![0; 32];
                getrandom::fill(&mut bytes).map_err(|_| unavailable())?;
                let mut file = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&self.key)
                    .map_err(|_| unavailable())?;
                file.write_all(&bytes)
                    .and_then(|_| file.sync_all())
                    .map_err(|_| unavailable())?;
                bytes
            }
            None => return Err(unavailable()),
        };
        UnboundKey::new(&AES_256_GCM, &bytes)
            .map(LessSafeKey::new)
            .map_err(|_| unavailable())
    }

    #[cfg(unix)]
    fn aad(&self) -> ring::aead::Aad<&[u8]> {
        ring::aead::Aad::from(
            self.file
                .file_name()
                .expect("slot filename")
                .as_encoded_bytes(),
        )
    }

    #[cfg(unix)]
    pub fn read(&self) -> Result<Option<Bundle>> {
        use ring::aead::Nonce;
        self.check_directories()?;
        let Some(mut bytes) = Self::private_file(&self.file)? else {
            return Ok(None);
        };
        let (nonce, data) = bytes.split_at_mut_checked(12).ok_or_else(unavailable)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| unavailable())?;
        let clear = self
            .cipher(false)?
            .open_in_place(nonce, self.aad(), data)
            .map_err(|_| unavailable())?;
        serde_json::from_slice(clear)
            .map(Some)
            .map_err(|_| unavailable())
    }

    #[cfg(unix)]
    pub fn save(&self, expected: &str, mut next: Bundle) -> Result<String> {
        use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};
        self.check_directories()?;
        // Serialize compare-and-replace across processes sharing the same private volume.
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(self.file.with_extension("lock"))
            .map_err(|_| unavailable())?;
        lock.lock().map_err(|_| unavailable())?;
        let before = self.read()?;
        if before
            .as_ref()
            .map(|v| v.revision.as_str())
            .unwrap_or_default()
            != expected
            || before.is_some_and(|old| old.team != next.team || old.user != next.user)
        {
            return Err(Error("Surface settings changed".into()));
        }
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| unavailable())?;
        next.revision = format!("{:032x}", u128::from_be_bytes(bytes));
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).map_err(|_| unavailable())?;
        let mut bytes = serde_json::to_vec(&next).map_err(|_| unavailable())?;
        self.cipher(true)?
            .seal_in_place_append_tag(
                ring::aead::Nonce::assume_unique_for_key(nonce),
                self.aad(),
                &mut bytes,
            )
            .map_err(|_| unavailable())?;
        let temp = self.file.with_extension(format!("{}.tmp", next.revision));
        let mut out = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|_| unavailable())?;
        let result = out
            .write_all(&nonce)
            .and_then(|_| out.write_all(&bytes))
            .and_then(|_| out.sync_all())
            .and_then(|_| fs::rename(&temp, &self.file));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
            return Err(unavailable());
        }
        Ok(next.revision)
    }

    #[cfg(not(unix))]
    pub fn read(&self) -> Result<Option<Bundle>> {
        Err(unavailable())
    }
    #[cfg(not(unix))]
    pub fn save(&self, _: &str, _: Bundle) -> Result<String> {
        Err(unavailable())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, PermissionsExt},
    };

    #[test]
    fn credentials_are_private_isolated_and_revision_checked() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "agent360-surface-{}-{}",
            std::process::id(),
            agent360_core::unix_time_ms()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let keys = dir.join("private-keys");
        fs::DirBuilder::new().mode(0o700).create(&keys).unwrap();
        let open = |app, agent, surface| Slot::new(dir.clone(), keys.clone(), app, agent, surface);
        let slot = open("demo", "gtm", "slack")?;
        let candidate = || Bundle {
            revision: String::new(),
            origin: String::new(),
            mode: "socket".into(),
            team: "team".into(),
            user: "bot".into(),
            bot_token: "fixture".into(),
            secret: "fixture".into(),
        };
        assert!(slot.read()?.is_none());
        let version = slot.save("", candidate())?;
        assert!(slot.save("", candidate()).is_err());
        assert!(
            slot.save(
                &version,
                Bundle {
                    user: "other".into(),
                    ..candidate()
                }
            )
            .is_err()
        );
        let reopened = open("demo", "gtm", "slack")?.read()?.unwrap();
        assert_eq!(reopened.revision, version);
        assert!(reopened.bot_token == "fixture");
        assert!(open("demo", "hr", "slack")?.read()?.is_none());
        assert!(open("other", "gtm", "slack")?.read()?.is_none());
        assert!(open("demo", "gtm", "other")?.read()?.is_none());
        let mut bytes = fs::read(&slot.file).unwrap();
        assert!(!bytes.windows(7).any(|w| w == b"fixture"));
        fs::set_permissions(&slot.file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(slot.read().is_err());
        fs::set_permissions(&slot.file, fs::Permissions::from_mode(0o600)).unwrap();
        bytes[14] ^= 1;
        fs::write(&slot.file, &bytes).unwrap();
        assert!(slot.read().is_err());
        assert!(slot.save(&version, candidate()).is_err());
        fs::remove_dir_all(dir).unwrap();
        Ok(())
    }
}
