pub(crate) fn examples() -> std::collections::BTreeMap<String, serde_json::Value> {
    [
        (
            "workflow/capacity-plan",
            serde_json::json!({"scheduled_at":32400}),
        ),
        (
            "workflow/lead-audit",
            serde_json::json!([{"company":"Demo","seats":12},{"seats":0}]),
        ),
        ("agent/gtm", serde_json::json!("What can you help with?")),
        ("agent/hr", serde_json::json!("How do I request leave?")),
        (
            "workflow/demo-follow-up",
            serde_json::json!("Prepare a product evaluation"),
        ),
        (
            "tool/qualify_lead",
            serde_json::json!({"company":"Demo","seats":12,"monthly_budget_usd":600}),
        ),
        (
            "model/gtm",
            serde_json::json!("Describe a sales demo in one sentence."),
        ),
        (
            "model/hr",
            serde_json::json!("Describe a leave request in one sentence."),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect()
}
