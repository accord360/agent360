fn main() -> agent360_sdk::Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    if command.as_deref() == Some("sources") {
        return agent360_sdk::sources::command(&args.collect::<Vec<_>>());
    }
    if command.as_deref() != Some("projects") {
        return Err(agent360_sdk::Error(
            "usage: agent360 projects list | projects show --project ID".into(),
        ));
    }
    agent360_sdk::workspace::projects_command(&args.collect::<Vec<_>>())
}
