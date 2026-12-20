use agent360_core::{ComponentCall, Contract, DeliveryInput, FanOutInput, FanOutOptions};
use serde_json::json;

#[test]
fn neutral_contracts_validate_addressed_payloads_and_roundtrip_targets() {
    let batch = Contract::typed::<FanOutInput>();
    assert!(batch.validate(&json!({"items":[{"key":"user-1","input":{"recipient":"user-1","content":"summary"}}]})).is_ok());
    assert!(batch.validate(&json!({"items":[{"input":{}}]})).is_err());
    assert!(
        Contract::typed::<DeliveryInput>()
            .validate(&json!({"content":"summary"}))
            .is_err()
    );
    assert!(
        Contract::typed::<DeliveryInput>()
            .validate(&json!({"recipient":"user","content":"summary","token":"unexpected"}))
            .is_err()
    );
    for target in [
        ComponentCall::FanOut {
            workflow: "deliver".into(),
            options: FanOutOptions::default(),
        },
        ComponentCall::Delivery {
            sink: "fixture".into(),
        },
    ] {
        let value = serde_json::to_value(target).unwrap();
        let recovered: ComponentCall = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(recovered).unwrap(), value);
    }
}
