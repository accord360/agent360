# Spec-driven development with OpenSpec

Agent360 uses [Fission AI OpenSpec](https://github.com/Fission-AI/OpenSpec) with
the `spec-driven` schema. The product baseline remains [PRODUCT.md](PRODUCT.md);
[DEVELOPMENT.md](DEVELOPMENT.md) describes what actually exists. The configuration
in `../openspec/config.yaml` gives workflows project constraints without turning
the entire roadmap into accepted specifications.

## Tooling and initialization

Setup was verified with the already-installed OpenSpec **2.1.1**. No JavaScript
application, package manifest or Node dependencies were added to this Rust repo.
The existing CLI is globally installed via npm; it was reused without upgrading
or changing global configuration. Its online update check was unavailable, so
this setup does not claim 2.1.1 is the latest release.

For another machine, use the [official installation instructions](https://github.com/Fission-AI/OpenSpec/blob/main/docs/installation.md).
The npm distribution requires Node.js 22.20.0 or newer (Node 26.13.1 was available
here); the standalone distribution does not require Node.js. Verify with
`openspec --version`.

The installed OpenSpec 2.1.1 `opencode` target generates shared skills directly
in `.agents/skills/`, which [OpenCode discovers automatically](https://opencode.ai/docs/skills/).
This was verified both in an isolated temporary project and in this workspace.
Upstream documentation still lists `.opencode/skills/` and `.opencode/commands/`;
the paths here reflect the installed CLI's actual output.
Regenerate the shared workflow skills from the repository root with:

```sh
openspec init --tools opencode --scope project --profile core --no-animation
```

The `opencode` target is recorded in `.agents/skills/.openspec-target`. There are no
Codex-specific generated files and no duplicate `.opencode/skills/` copies.
The existing Symposium Rust helper skills, `rust-best-practice` and
`find-crate-source`, are also shared under `.agents/skills/`. Their `SKILL.md`
files are versioned; their local installer markers remain ignored.
`openspec install` installs the CLI binary; it is not the workflow-skill setup
command. Existing clones already contain the generated skills and need only the
CLI to run the workflows.

## Workflow in OpenCode

Open OpenCode at this repository root and ask it to use the appropriate skill by
name, for example: “Use openspec-explore to investigate this idea.” Shared skills
are discovered automatically; this setup does not install `/opsx-*` custom commands.
Start a fresh session if an already-running client has cached its skill inventory.

| Skill | Purpose |
| --- | --- |
| `openspec-explore` | Investigate requirements and approaches |
| `openspec-propose` | Create a proposal and its planning artifacts |
| `openspec-update-change` | Revise an existing change |
| `openspec-apply-change` | Implement a planned change |
| `openspec-sync-specs` | Merge change specs into main specs |
| `openspec-archive-change` | Archive a completed change |

All six skills are generated under `.agents/skills/<skill-name>/SKILL.md`.
Follow the generated workflow instructions and the user's requested scope.
No feature proposal or platform behavior was added during this bootstrap.

## Inspect and validate

Run from the repository root:

```sh
openspec doctor --json
openspec context --json
openspec schemas --json
openspec list --json
openspec list --specs --json
openspec status --all --json
openspec validate --all --strict --json --no-interactive
```

The changes `harness-neutral-core`, `application-registry` and
`agent-platform-foundation` cover the core paths, application composition and
implemented graph/dispatch/recovery/startup foundation. The umbrella tasks record
verified checks and explicit unverified live integrations. Main `openspec/specs/` contains eleven synced completed capabilities. Four
reconciled changes are archived; platform foundation retains its live Slack
acceptance task until dedicated interactive/Socket evidence exists. Validation checks the scoped artifacts, not
conformance of the entire platform to its product design. Use
`openspec status --change <change-name>` and `openspec validate <change-name> --strict`
to inspect it. OpenSpec validation checks artifacts; the Rust formatting, Clippy
and test checks still run separately through `.githooks/pre-commit`.

The project root, schema, generated OpenCode skill files and empty-state commands
have been verified.
OpenCode client discovery has not been tested interactively in this environment.
