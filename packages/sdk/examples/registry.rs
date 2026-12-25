//! The embedding application supplies the verified caller's allowed catalog keys.
use agent360_sdk::prelude::*;

fn main() -> Result<()> {
    let manifest = ApplicationBuilder::new("sales")
        .release("v2")
        .agent(
            AgentBuilder::new("helper")
                .model(Model::new(EchoProvider, "fixture/echo"))
                .build()?,
        )
        .into_config()?;
    assert!(manifest.validate_manifest().is_empty());
    let host = agent360_sdk::Host::from_config(manifest)?;
    let allowed = [RegistryKind::Agent.key("helper")].into();
    let registry = host.registry(DiscoveryScope::Only(&allowed));
    let agent = registry.resolve("agent/helper")?;
    assert_eq!(registry.list().len(), 1);
    println!("{} {}", agent.id, agent.version);
    Ok(())
}
