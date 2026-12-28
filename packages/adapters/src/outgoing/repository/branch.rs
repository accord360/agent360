//! Ephemeral bare index only. No checkout, repository configuration, filters or hooks.
use super::*;
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn write(
    ctx: &ReviewContext<'_>,
    patch: &ReviewPatch,
    url: &str,
    auth: &str,
) -> Reply<ObjectId> {
    ctx.check()?;
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| Failure::Unavailable)?;
    let dir = std::env::temp_dir().join(format!(
        "agent360-review-{:032x}",
        u128::from_be_bytes(bytes)
    ));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir).map_err(|_| Failure::Unavailable)?;
    let dir = Scratch(dir);
    let date = format!("@{} +0000", patch.created_ms / 1000);
    let git = |args: &[&str], input: &str| -> Reply<String> {
        ctx.check()?;
        let mut cmd = Command::new("git");
        cmd.current_dir(&dir.0)
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env(
                "GIT_ALLOW_PROTOCOL",
                if cfg!(test) && auth.is_empty() {
                    "file"
                } else {
                    "https"
                },
            )
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "http.extraHeader")
            .env("GIT_CONFIG_VALUE_0", auth)
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .args([
                "--no-replace-objects",
                "-c",
                "user.name=Agent360 Studio",
                "-c",
                "user.email=studio@example.invalid",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "http.followRedirects=false",
                "-c",
                "credential.helper=",
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
                "-c",
                "http.lowSpeedLimit=100",
                "-c",
                "http.lowSpeedTime=8",
            ])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|_| Failure::Unavailable)?;
        let mut pipe = child.stdin.take().ok_or(Failure::Unavailable)?;
        let out = child.stdout.take().ok_or(Failure::Unavailable)?;
        let input = input.as_bytes().to_owned();
        let worker = std::thread::spawn(move || {
            pipe.write_all(&input)?;
            drop(pipe);
            let mut data = String::new();
            out.take(4097).read_to_string(&mut data)?;
            Ok::<_, std::io::Error>(data)
        });
        let start = Instant::now();
        loop {
            if ctx.check().is_err() || start.elapsed() > Duration::from_secs(12) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Cancelled);
            }
            if let Some(result) = child.try_wait().map_err(|_| Failure::Unavailable)? {
                if !result.success() {
                    return Err(Failure::Unavailable);
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        let data = worker
            .join()
            .map_err(|_| Failure::Unavailable)?
            .map_err(|_| Failure::Unavailable)?;
        check(data.len() <= 4096)?;
        Ok(data.trim_end().to_string())
    };
    let base = &ctx.base.0;
    let branch = format!("refs/heads/{}", ctx.branch);
    let target = format!("refs/heads/{}", ctx.scope.target);
    let parent = patch.expected.as_ref().unwrap_or(ctx.base);
    check(parent.format()? == ctx.base.format()?)?;
    git(
        &[
            "init",
            "--bare",
            "--template=",
            &format!("--object-format={}", ctx.base.format()?),
        ],
        "",
    )?;
    git(
        &[
            "fetch",
            "--no-tags",
            "--no-recurse-submodules",
            "--depth=1",
            url,
            base,
        ],
        "",
    )?;
    if parent != ctx.base {
        git(
            &[
                "fetch",
                "--no-tags",
                "--no-recurse-submodules",
                "--depth=1",
                url,
                &parent.0,
            ],
            "",
        )?;
    }
    // Every replacement describes the complete tree delta from the verified destination.
    git(&["read-tree", base], "")?;
    check(!patch.files.is_empty() && patch.files.len() <= 16)?;
    for (path, data) in &patch.files {
        let relative = if ctx.scope.root == "." {
            path.as_str()
        } else {
            path.strip_prefix(&format!("{}/", ctx.scope.root))
                .ok_or(Failure::Denied)?
        };
        check(
            safe_path(path)
                && (agent360_application::valid_source_path(relative)
                    || relative == "studio.bindings.json")
                && data.len() <= FILE_LIMIT,
        )?;
        let line = git(&["ls-tree", base, "--", path], "")?;
        let blob = git(&["hash-object", "-w", "--stdin"], data)?;
        if line.is_empty() {
            // The verified registration and new regular files travel together.
            let entry = if ctx.scope.root == "." {
                "src/agent360_src/project.rs".to_owned()
            } else {
                format!("{}/src/agent360_src/project.rs", ctx.scope.root)
            };
            let (directory, name) = relative.rsplit_once('/').ok_or(Failure::Missing)?;
            let folder = directory
                .strip_prefix("src/agent360_src/")
                .ok_or(Failure::Missing)?;
            check(
                patch.files.contains_key(&entry)
                    && match folder {
                        "agents" | "workflows" | "triggers" => name.ends_with(".rs"),
                        "agents/prompts" => name.ends_with(".md"),
                        _ => false,
                    },
            )?;
            git(
                &[
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    "100644",
                    &blob,
                    path,
                ],
                "",
            )?;
        } else {
            let mode = line.split_whitespace().next().ok_or(Failure::Missing)?;
            check(matches!(mode, "100644" | "100755") && line.ends_with(&format!("\t{path}")))?;
            git(&["update-index", "--cacheinfo", mode, &blob, path], "")?;
        }
    }
    let tree = git(&["write-tree"], "")?;
    let commit = ObjectId(git(
        &[
            "commit-tree",
            &tree,
            "-p",
            &parent.0,
            "-m",
            "Review Agent360 project changes",
        ],
        "",
    )?);
    check(commit.format()? == ctx.base.format()?)?;
    let refs = git(&["ls-remote", "--refs", url, &target, &branch], "")?;
    let head = |key: &str| {
        refs.lines()
            .filter_map(|s| s.split_once('\t'))
            .find(|(_, k)| *k == key)
            .map(|(v, _)| v.to_string())
    };
    if head(&target).as_ref() != Some(base) {
        return Err(Failure::Stale);
    }
    let actual = head(&branch);
    if actual.as_ref() == Some(&commit.0) {
        return Ok(commit);
    }
    if actual.as_ref() != patch.expected.as_ref().map(|v| &v.0) {
        return Err(Failure::Stale);
    }
    git(
        &[
            "push",
            "--no-follow-tags",
            url,
            &format!("{}:{branch}", commit.0),
        ],
        "",
    )?;
    Ok(commit)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_git_roundtrip_and_conflict() -> Reply<()> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        let tmp =
            Scratch(std::env::temp_dir().join(format!("git-test-{}", u128::from_be_bytes(bytes))));
        fs::create_dir(&tmp.0).unwrap();
        let git = |args: &[&str]| {
            let result = Command::new("git")
                .current_dir(&tmp.0)
                .env_clear()
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .args([
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(result.status.success(), "git {args:?}");
            String::from_utf8(result.stdout).unwrap().trim().to_string()
        };
        git(&["init", "-b", "main"]);
        let file = "src/agent360_src/project.rs";
        fs::create_dir_all(tmp.0.join("src/agent360_src")).unwrap();
        fs::write(tmp.0.join(file), "original").unwrap();
        fs::write(tmp.0.join("README"), "untouched").unwrap();
        git(&["add", "."]);
        git(&["commit", "-m", "base"]);
        let base = ObjectId(git(&["rev-parse", "HEAD"]));
        let branch = format!("agent360/{}", "a".repeat(64));
        let repo = Repository {
            id: "1".into(),
            locator: "org/project".into(),
        };
        let grant = Grant {
            tenant: "one".into(),
            principal: "editor".into(),
            instance: "git".into(),
            installation: "one".into(),
            repositories: vec![repo.clone()],
            review: true,
            local_apply: false,
            expires_ms: agent360_core::unix_time_ms() + 60000,
        };
        let scope = ReviewScope {
            tenant: grant.tenant.clone(),
            principal: grant.principal.clone(),
            instance: grant.instance.clone(),
            installation: grant.installation.clone(),
            repository: repo,
            project: "test".into(),
            root: ".".into(),
            target: "main".into(),
        };
        let control = ExecutionControl::default();
        let ctx = ReviewContext {
            scope: &scope,
            grant: &grant,
            base: &base,
            branch: &branch,
            control: &control,
        };
        let mut patch = ReviewPatch {
            files: [(file.into(), "first".into())].into(),
            expected: None,
            created_ms: agent360_core::unix_time_ms(),
        };
        let url = format!("file://{}", tmp.0.display());
        let send = |p: &ReviewPatch| write(&ctx, p, &url, "");
        let first = send(&patch)?;
        assert_eq!(send(&patch)?, first);
        assert_eq!(git(&["rev-parse", "main"]), base.0);
        assert_eq!(git(&["diff", "--name-only", "main", &branch]), file);
        patch.files.insert(file.into(), "second".into());
        assert_eq!(send(&patch), Err(Failure::Stale));
        let added = "src/agent360_src/agents/demo.rs";
        patch.files.insert(added.into(), "// new agent".into());
        patch.expected = Some(first.clone());
        let second = send(&patch)?;
        assert_eq!(git(&["rev-parse", &format!("{}^", second.0)]), first.0);
        assert_eq!(git(&["show", &format!("{branch}:{file}")]), "second");
        assert_eq!(git(&["show", &format!("{branch}:{added}")]), "// new agent");
        assert_eq!(
            write(
                &ReviewContext {
                    branch: "main",
                    ..ctx
                },
                &patch,
                &url,
                ""
            ),
            Err(Failure::Invalid)
        );
        git(&["clone", "-q", &url, "consumer"]);
        git(&["merge", "--ff-only", &branch]);
        git(&["-C", "consumer", "pull", "--ff-only"]);
        assert_eq!(
            fs::read_to_string(tmp.0.join("consumer").join(file)).unwrap(),
            "second"
        );
        git(&["commit", "--allow-empty", "-m", "independent"]);
        git(&["-C", "consumer", "pull", "--ff-only"]);
        assert_eq!(
            git(&["-C", "consumer", "rev-parse", "HEAD"]),
            git(&["rev-parse", "main"])
        );
        assert_eq!(send(&patch), Err(Failure::Stale));
        Ok(())
    }
}
