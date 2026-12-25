//! Offline example. The embedding host authenticates the principal before SDK use.
use agent360_sdk::{AccessRequest, Grant, Operation, prelude::*, unix_time_ms};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn main() -> Result<()> {
    let enabled = Arc::new(AtomicBool::new(true));
    let flag = enabled.clone();
    let expires_at_ms = unix_time_ms() + 60_000;
    let host = ApplicationBuilder::new("sales")
        .authorizer(move |request: &AccessRequest| {
            (flag.load(Ordering::Acquire)
                && request.subject == "viewer"
                && matches!(&request.operation,Operation::InspectRun(id) if id=="sample"))
            .then(|| Grant {
                request: request.clone(),
                expires_at_ms,
            })
        })
        .build()?;
    let caller = VerifiedCaller::new("viewer")?;
    let check = || {
        host.application()
            .authorize(&caller, Operation::InspectRun("sample".into()))
    };
    check()?;
    enabled.store(false, Ordering::Release);
    assert!(check().is_err());

    let model = Model::new(EchoProvider, "fixture/echo").require(ModelOperation::ToolCalls);
    assert!(
        model
            .capabilities()
            .require(&[ModelOperation::ImageInput])
            .is_err()
    );
    model.capabilities().require(&[ModelOperation::ToolCalls])?;
    Ok(())
}
