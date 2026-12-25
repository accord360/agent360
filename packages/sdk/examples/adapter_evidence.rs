use agent360_sdk::{EvidenceEnvironment::Offline, Result, evidence::*};
fn main() -> Result<()> {
    let b = Binding {
        adapter: "local".into(),
        version: "1".into(),
        target: "fixture".into(),
        protocol: "v1".into(),
        role: Role::Chat,
    };
    let mut catalog = Catalog::default();
    catalog.register(Descriptor {
        binding: b.clone(),
        max_items: 1,
        cancellation: false,
        support: Support::Declared,
    })?;
    catalog.record(Evidence {
        binding: b.clone(),
        suite: "echo".into(),
        environment: Offline,
        passed: true,
    })?;
    let grants = [b.clone()].into();
    let discovery = catalog.scoped(&grants);
    discovery.require(&b, Offline, 1)?;
    assert!(
        discovery
            .require(
                &Binding {
                    role: Role::Embedding,
                    ..b
                },
                Offline,
                1
            )
            .is_err()
    );
    Ok(())
}
