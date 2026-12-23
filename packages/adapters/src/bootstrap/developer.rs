//! Private developer credentials for opt-in local Studio deployments.
use super::{Error, Result, SecretString};
use std::{
    fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
};

fn random_hex() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| Error("Studio token generation failed".into()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn persisted(dir: &Path) -> Result<String> {
    let failure = |_| Error("Cannot access private Studio token storage".into());
    let meta = fs::symlink_metadata(dir).map_err(failure)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
        return Err(Error(
            "Studio token directory must be private (0700)".into(),
        ));
    }
    let path = dir.join("token");
    if !path.try_exists().map_err(failure)? {
        // Publish complete credentials atomically without replacing a concurrent winner.
        let temp = dir.join(random_hex()?);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(failure)?;
        let token = random_hex()?;
        let result = file
            .write_all(token.as_bytes())
            .and_then(|_| file.sync_all())
            .and_then(|_| fs::hard_link(&temp, &path));
        fs::remove_file(temp).map_err(failure)?;
        if let Err(e) = result
            && e.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(failure(e));
        }
    }
    let meta = fs::symlink_metadata(&path).map_err(failure)?;
    if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 {
        return Err(Error("Studio token must be a private file (0600)".into()));
    }
    fs::read_to_string(path).map_err(failure)
}

/// An explicitly empty setting selects the persistent generated credential.
pub fn studio_token(configured: &str, chat: &str, dir: &Path) -> Result<SecretString> {
    let value = if configured.is_empty() {
        persisted(dir)?
    } else {
        configured.to_owned()
    };
    if value == chat {
        return Err(Error("Studio token must differ from the chat token".into()));
    }
    if value.len() < 24 || value.len() > 1024 || !value.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Error(
            "Studio token must contain 24–1024 printable ASCII characters without spaces".into(),
        ));
    }
    Ok(SecretString::new(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;
    #[test]
    fn project_credentials_are_private_stable_and_overridable() -> Result<()> {
        let root = std::env::temp_dir().join(random_hex()?);
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let chat = "this-is-the-distinct-chat-credential";
        let first = studio_token("", chat, &root)?;
        assert_eq!(first.expose().len(), 64);
        assert_eq!(
            fs::metadata(root.join("token"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let custom = "private-studio-developer-value";
        assert!(studio_token(custom, chat, &root)?.expose() == custom);
        assert!(studio_token("", chat, &root)?.expose() == first.expose());
        for invalid in [
            chat,
            "short-value",
            "this credential includes spaces",
            "unacceptable\ncontrol-character",
        ] {
            let Err(err) = studio_token(invalid, chat, &root) else {
                panic!("invalid credential accepted")
            };
            assert!(!err.0.contains(invalid));
        }
        fs::set_permissions(root.join("token"), fs::Permissions::from_mode(0o644)).unwrap();
        assert!(studio_token("", chat, &root).is_err());
        fs::remove_file(root.join("token")).unwrap();
        fs::remove_dir(root).unwrap();
        Ok(())
    }
}
