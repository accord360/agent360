//! Durable review of a real GTM qualification with an offline model.
use agent360_sdk::{
    authoring::{Named, Workflow},
    *,
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};
#[allow(dead_code)]
#[path = "../src/agent360_src/settings/constants.rs"]
pub mod constants;
mod agent360_src {
    pub mod settings {
        pub use crate::constants;
    }
}
#[path = "../src/agent360_src/tools/qualify_lead.rs"]
mod qualification;
use qualification::{LeadInput, qualify_lead};
const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "review");
const PROMPT: ProjectSource = ProjectSource::new(
    "src/agent360_src/agents/prompts/gtm.md",
    include_str!("../src/agent360_src/agents/prompts/gtm.md"),
);

struct Review(Arc<AtomicUsize>);
impl ModelProvider for Review {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        if self.0.fetch_add(1, SeqCst) == 0 {
            return Err(ProviderError::new("custom", ProviderErrorKind::Transport)
                .with_parameter("retryable"));
        }
        if r.messages.last().unwrap().role == Role::Tool {
            return Ok(ModelResponse::text(&r.model, "reviewed"));
        }
        Ok(ModelResponse::tool_call(
            &r.model,
            "one",
            "review_lead",
            json!({"company":"Acme","monthly_budget_usd":400}),
        ))
    }
}
#[derive(serde::Deserialize, serde::Serialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
#[serde(deny_unknown_fields)]
struct Prospect {
    company: String,
    monthly_budget_usd: u32,
}

#[test]
fn reopen_after_clarification_and_review() -> Result<()> {
    let effects = Arc::new(AtomicUsize::new(0));
    let count = effects.clone();
    let review = authoring::Tool::asking(
        "review_lead",
        "Review a lead",
        "How many seats?",
        move |lead: Prospect, seats: u32, _| {
            count.fetch_add(1, SeqCst);
            qualify_lead(LeadInput {
                company: lead.company,
                monthly_budget_usd: lead.monthly_budget_usd,
                seats,
            })
        },
    );
    let attempts = Arc::new(AtomicUsize::new(0));
    let builder = register! {Project::builder("review",SRC);
        step(builtins::CALL_AGENT);
        model("fixture",Model::new(Review(attempts.clone()),"fixture/review"),SRC);
        tool(review.registration(),SRC);
    };
    let builder = Named::new(
        "gtm",
        SRC,
        LlmAgent::new("GTM")
            .instructions(PROMPT)
            .model_profile("fixture")
            .tool("review_lead")
            .tool_policy(ToolPolicy::default().ask_caller_when(|r| r.call.name == "review_lead"))
            .limits(3),
    )
    .select_agent(builder)?;
    let project = Named::new(
        "review",
        SRC,
        Workflow::<String, String>::deferred(|b| {
            WorkflowBuilder::new("review")
                .then(b.call_agent::<String, String>("gtm")?)
                .build()
        }),
    )
    .select_workflow(builder)?
    .build()?;
    let path = std::env::temp_dir().join(format!(
        "gtm-review-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || Host::from_config(project.config(Arc::new(SqliteStore::open(&path)?))?);
    for id in ["approve", "cancel"] {
        let run = open()?.application().run_workflow(
            "review",
            id,
            json!("Qualify Acme"),
            Invocation {
                caller: "owner".into(),
                ..Default::default()
            },
        )?;
        assert_eq!(run.status, RunStatus::WaitingForInput, "{:?}", run.error);
        let handle = || Ok::<_, Error>(open()?.run_handle(id, VerifiedCaller::new("owner")?));
        let page = handle()?.output(None)?;
        assert!(page.idle());
        let question = handle()?.tool_questions()?.remove(0);
        assert_eq!(page.pending, std::slice::from_ref(&question.id));
        let seats = || ToolAnswer {
            id: question.id.clone(),
            value: json!(12),
            reason: None,
        };
        assert!(
            open()?
                .run_handle(id, VerifiedCaller::new("other")?)
                .answer_tool(seats())
                .is_err()
        );
        if id == "cancel" {
            handle()?.cancel()?;
            assert!(handle()?.answer_tool(seats()).is_err());
            assert_eq!(effects.load(SeqCst), 1);
            continue;
        }
        handle()?.answer_tool(seats())?;
        assert!(handle()?.answer_tool(seats()).is_err());
        let next = handle()?.output(Some(page.cursor))?;
        let approval = handle()?.tool_questions()?.remove(0);
        assert_eq!(next.pending, std::slice::from_ref(&approval.id));
        assert_eq!(approval.clarification, Some(json!(12)));
        assert_eq!(effects.load(SeqCst), 0);
        let accepted = handle()?.answer_tool(ToolAnswer {
            id: approval.id,
            value: json!(true),
            reason: None,
        })?;
        assert_eq!(accepted.output, Some(json!("reviewed")));
        assert_eq!(attempts.load(SeqCst), 3);
        let done = handle()?.output(Some(next.cursor))?;
        assert!(done.idle());
        assert_eq!(done.frames.last().unwrap()["content"], "reviewed");
        assert!(handle()?.output(Some(done.cursor))?.frames.is_empty());
        assert_eq!(effects.load(SeqCst), 1);
    }
    std::fs::remove_file(path).unwrap();
    Ok(())
}
