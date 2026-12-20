//! Generate the JSON imported by Studio from the SDK's public vocabulary.
use agent360_sdk::telemetry::{attribute, catalog, label, metric, operation, outcome};
fn main() {
    let values = catalog();
    assert_eq!(values["operation"]["TOOL"], operation::TOOL);
    assert_eq!(values["metric"]["COUNT"], metric::COUNT);
    assert_eq!(values["outcome"]["SUCCESS"], outcome::SUCCESS);
    assert_eq!(values["label"]["OPERATION"], label::OPERATION);
    for field in [attribute::RUN_ID, attribute::TRACE_ID, attribute::SPAN_ID] {
        assert!(
            !values["label"]
                .as_object()
                .unwrap()
                .values()
                .any(|v| v == field)
        );
    }
    println!("{values:#}");
}
