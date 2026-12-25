use agent360_sdk::{EvidenceEnvironment::*, Result, evidence::*};
#[test]
fn role_version_live_and_grant_are_independent() -> Result<()> {
    let mut c = Catalog::default();
    let binding = |version: &str, role| Binding {
        adapter: "fixture".into(),
        version: version.into(),
        target: "local".into(),
        protocol: "v1".into(),
        role,
    };
    let chat = binding("1", Role::Chat);
    let checkpoint = binding("1", Role::WorkflowCheckpoint);
    let vector = binding("1", Role::VectorSearch);
    let next = binding("2", Role::WorkflowCheckpoint);
    let retrieval = binding("1", Role::Retrieval);
    let grants = [
        chat.clone(),
        checkpoint.clone(),
        vector.clone(),
        next.clone(),
    ]
    .into();
    for b in [&chat, &checkpoint, &vector, &next, &retrieval] {
        c.register(Descriptor {
            binding: b.clone(),
            max_items: 1,
            cancellation: false,
            support: Support::Declared,
        })?;
    }
    for b in [&chat, &checkpoint, &retrieval] {
        c.record(Evidence {
            binding: b.clone(),
            suite: "role-v1".into(),
            environment: Offline,
            passed: true,
        })?;
    }
    let d = c.scoped(&grants);
    assert!(d.describe(&retrieval, Offline).is_none());
    assert_eq!(d.evidence(&retrieval).count(), 0);
    d.require(&checkpoint, Offline, 1)?;
    assert_eq!(d.evidence(&checkpoint).count(), 1);
    assert!(d.require(&vector, Offline, 1).is_err());
    assert!(d.require(&next, Offline, 1).is_err());
    assert!(d.require(&checkpoint, Live, 1).is_err());
    assert!(d.require(&chat, Offline, 2).is_err());
    let mut calls = 0;
    let _ = d
        .require(&binding("1", Role::Embedding), Offline, 1)
        .map(|_| calls += 1);
    assert_eq!(calls, 0);
    Ok(())
}
