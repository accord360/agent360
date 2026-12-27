//! cargo run --locked -p agent360-sdk --example workflows
use agent360_sdk::{MemoryRunStore, Result, VerifiedCaller, unix_time_ms, workflows::*};
use serde_json::json;
use std::sync::Arc;
fn main() -> Result<()> {
    let who = VerifiedCaller::new("owner")?;
    let mut e = Engine::new(
        Arc::new(MemoryRunStore::default()),
        "demo",
        "v1",
        |who, _, _| who == "owner",
    )?;
    e.bind(
        "increment",
        Binding::typed::<String, String>("v1", true, |input, ctx| {
            assert!(ctx.state().get("private").is_none());
            let n = ctx.state()["count"].as_i64().unwrap() + 1;
            ctx.update_state(json!({"count":n}))?;
            Ok(input.to_uppercase())
        })?,
    )?;
    let defs=serde_json::from_value(json!([
        {"id":"parent","version":"v1","input":{"type":"string"},"output":{"type":"string"},
         "state":{"type":"object","additionalProperties":false,"properties":{"count":{"type":"integer"},"private":{"type":"string"}},"required":["count","private"]},
         "steps":[{"id":"child","read":["count"],"write":["count"],"op":{"kind":"child","workflow":"child"}}]},
        {"id":"child","version":"v1","input":{"type":"string"},"output":{"type":"string"},
         "state":{"type":"object","additionalProperties":false,"properties":{"count":{"type":"integer"}},"required":["count"]},
         "steps":[{"id":"edit","read":["count"],"write":["count"],"op":{"kind":"call","binding":"increment"}}]}
    ])).unwrap();
    e.publish(&who, defs)?;
    let done = e.start(
        &who,
        Start {
            id: "sample".into(),
            workflow: "parent".into(),
            input: json!("hello"),
            state: json!({"count":0,"private":"retained"}),
            runner: "native".into(),
            deadline_ms: unix_time_ms() + 30000,
        },
    )?;
    assert_eq!(done.output, Some(json!("HELLO")));
    assert_eq!(done.state, json!({"count":1,"private":"retained"}));
    println!("Child completed. Count is {}", done.state["count"]);
    Ok(())
}
