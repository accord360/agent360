fn main() {
    agent360_sdk_build::build_in(
        "../../..",
        &[
            "Cargo.toml",
            "Cargo.lock",
            "packages",
            "apps/examples/gtm-agents",
            ".cargo",
            "rust-toolchain.toml",
            "agent360.workspace.json",
        ],
    );
}
