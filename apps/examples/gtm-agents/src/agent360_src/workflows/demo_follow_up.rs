use crate::agent360_src::steps::internal_draft::internal_draft;
use agent360_sdk::{Effect, Workflow, WorkflowBuilder, map};
pub(super) const FOLLOW_UP: &str = "demo-follow-up";

#[agent360_sdk::workflow(name = FOLLOW_UP)]
pub(crate) fn demo_follow_up() -> Workflow<String, String> {
    Workflow::deferred(|ctx| {
        let agenda = map("demo-agenda", |review: String| {
            Ok(format!(
                "Demo agenda: confirm goals, walk through pricing, agree on next steps. Sales review: {review}"
            ))
        });
        let discovery = map("discovery-questions", |_: String| {
            Ok("Who owns the evaluation? What is the rollout timeline?".to_string())
        });
        WorkflowBuilder::new(FOLLOW_UP)
            .max_steps(8)
            .start(agent360_sdk::builtins::START)
            .then(map("sales-context", Ok::<String, _>))
            .parallel(
                ctx,
                [("Agenda", agenda), ("Discovery", discovery)],
                "assemble",
                |parts| Ok(parts.join("\n")),
            )?
            .then(internal_draft::definition().placement(Effect::Pure))
            .end(agent360_sdk::builtins::END)
    })
}
