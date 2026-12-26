//! GTM application with offline fixtures and an opt-in Gemini model path.

mod application;

mod constants {
    pub const DEFAULT_TOKEN: &str = "agent360-local-demo";
    pub const APPLICATION_KEY: &str = "gtm-agents-demo";

    pub const GTM: &str = "gtm";
    pub const HR: &str = "hr";
    pub const GTM_FLOW: &str = "gtm-flow";
    pub const HR_FLOW: &str = "hr-flow";
    pub const ANSWER_STEP: &str = "answer";
    pub const HR_MODEL: &str = "hr-model";
    pub const GTM_MODEL: &str = "gtm-model";
    pub const QUALIFY_LEAD: &str = "qualify_lead";
    pub const USER_MESSAGE: &str = "user-message";
    #[cfg(test)]
    pub const GTM_WEBHOOK: &str = "gtm-webhook";
    pub const WEB: &str = "web";
    pub const SLACK: &str = "slack";
    pub const DEMO_OWNER: &str = "demo-owner";
    pub const FIXTURE_WORKSPACE: &str = "demo-team";
    pub const FIXTURE_MEMBER: &str = "demo-user";
    pub const ENVIRONMENT_PREFIX: &str = "AGENT360_EXAMPLE_";
    pub const APPROVAL_FLAG: &str = "--require-gtm-approval";
}

mod agent360_src {
    //! Module wiring only. The portable project owns every active registration.
    pub(crate) mod project;
    mod agents {
        pub(super) mod gtm;
        pub(super) mod hr;
    }
    mod processors {
        pub(super) mod lead_qualification;
        pub(super) mod verified_follow_up;
    }
    mod memory {
        pub(super) mod gtm_memory;
        pub(super) mod hr_memory;
    }
    pub(crate) mod workflows {
        pub(super) mod batch_follow_up;
        pub(super) mod capacity_plan;
        pub(super) mod demo_follow_up;
        pub(super) mod discount_review;
        pub(crate) mod gtm_flow;
        pub(crate) mod hr_flow;
        pub(super) mod lead_audit;
        pub(crate) mod lead_intake;
        pub(crate) mod lead_qualification_report;
        pub(crate) mod qualify_lead;
    }
    mod steps {
        mod generate_response;
        pub(super) mod graph;
        pub(super) mod internal_draft;
        mod legacy;

        pub(super) use generate_response::generate_response;
        pub(super) use legacy::answer as legacy_answer;
    }

    pub(crate) mod tools {
        #[path = "qualify_lead.rs"]
        mod handlers;

        pub(crate) use handlers::{LeadInput, Qualification, qualify_lead};
    }

    mod channels {
        pub(super) mod replies;
        mod slack;
        mod web;

        pub(super) use slack::slack;
        pub(super) use web::web;
    }

    pub(crate) mod settings {
        pub(crate) mod defaults;
        pub(crate) mod inputs;
    }
    pub(crate) mod models {
        pub(crate) mod gemini_flash;
        pub(crate) mod offline;
    }
    mod triggers {
        pub(super) mod daily_capacity;
        pub(super) mod discount_request;
        pub(super) mod gtm_webhook;
        pub(super) mod lead_import;
        pub(super) mod routes;
    }
    pub(crate) mod storage {
        pub(crate) mod primary;
    }
    pub(crate) mod notifications {
        pub(crate) mod slack;
    }

    mod tables {
        pub(super) mod lead_qualifications;
        pub(super) mod leads;
    }
    mod workspaces {
        pub(super) mod lead_reports;
    }
    mod sandboxes {
        pub(super) mod report_builder;
    }
}

fn main() -> agent360_sdk::Result<()> {
    use agent360_sdk::workspace::{Inventory, projects_command};
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|a| a == "projects") {
        return projects_command(&args[1..]);
    }
    let project = if args.first().is_some_and(|a| a == "--project") {
        if args.len() < 2 {
            return Err(agent360_sdk::Error("missing project ID".into()));
        }
        Some(args.drain(..2).nth(1).unwrap())
    } else {
        None
    };
    let inventory = Inventory::configured()?;
    let selected = match &inventory {
        Some(i) => {
            let selection = i.select(project.as_deref())?;
            selection.verify(constants::APPLICATION_KEY, &application::compiled_hashes()?)?;
            Some(selection)
        }
        None if project.is_some() => {
            return Err(agent360_sdk::Error("workspace is not configured".into()));
        }
        None => None,
    };
    if let Some(command @ ("generate-sources" | "check-sources" | "inspect-sources")) =
        args.first().map(String::as_str)
    {
        let project = agent360_src::project::project(
            &agent360_src::models::gemini_flash::Models::Fixture,
            false,
        )?;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Some(selection) = selected
            && command != "inspect-sources"
        {
            let denied =
                || agent360_sdk::Error("selected checkout does not match the build root".into());
            let authorized = std::path::PathBuf::from(
                std::env::var_os("AGENT360_WORKSPACE_ROOT").ok_or_else(denied)?,
            )
            .join(&selection.binding.root)
            .canonicalize()
            .map_err(|_| denied())?;
            if authorized != root.canonicalize().map_err(|_| denied())? {
                return Err(denied());
            }
        }
        return if command == "generate-sources" {
            project.generate_sources(root)
        } else {
            let sources = project.compiled_sources(&application::compiled_hashes()?)?;
            if command == "inspect-sources" {
                let manifest = project.inspect_sources(&sources)?;
                println!("{}", serde_json::json!(manifest));
                Ok(())
            } else {
                project.check_sources(root).map(|_| ())
            }
        };
    }
    agent360_sdk::observability::init_from_env()?;
    let _telemetry = agent360_sdk::observability::start_telemetry()?;
    application::launch(args, selected)
}
