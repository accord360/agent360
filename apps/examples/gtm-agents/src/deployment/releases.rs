use super::*;
pub(super) fn restore(config: &mut LaunchConfig, base: &str, require_approval: bool) -> Result<()> {
    if let Some(index) = config.runtime.project_sources.as_mut() {
        index.replacements.insert(
            format!("workflow/{}", crate::deployment::recovery::ID),
            format!("tool/{QUALIFY_LEAD}"),
        );
    }
    let previous = format!("{base}-v1");
    let v2 = format!("{base}-v2");
    let v3 = format!("{base}-v3");
    let v4 = format!("{base}-v4");
    crate::deployment::recovery::chat(config, [&previous, &v2, &v3, &v4], require_approval)?;
    agent360_sdk::migration::restore_notification_batches(
        config,
        "notification-test",
        [&previous, &v2],
        &[&v3, &v4],
    )?;
    crate::deployment::recovery::retain_v4(config, &v4)?;
    // Older agents used the tool directly. Only a persisted checkpoint can resolve this path.
    for release in [&previous, &v2, &v3] {
        let (name, tool) = crate::agent360_src::tools::qualify_lead::qualify_lead::register();
        config
            .runtime
            .selected
            .prior_tools
            .insert((release.clone(), name), tool);
    }
    // Unchanged workflows may also have in-flight runs under the previous release.
    for (id, graph) in &config.workflows {
        if matches!(id.as_str(), GTM_FLOW | HR_FLOW) {
            continue;
        }
        let graph = &crate::deployment::recovery::prior_controls(graph)?;
        let retained = if id == "lead-intake" {
            crate::deployment::recovery::prior_intake(graph, true)?
        } else {
            graph.clone()
        };
        config.recovery.push((v4.clone(), retained));
        let old;
        let graph = if id == "lead-intake" {
            old = crate::deployment::recovery::prior_intake(graph, false)?;
            &old
        } else {
            graph
        };
        config.recovery.push((v3.clone(), graph.clone()));
        if id == workflows::lead_qualification_report::ID {
            continue;
        }
        config.recovery.push((v2.clone(), graph.clone()));
        if !config
            .recovery
            .iter()
            .any(|(release, old)| *release == previous && old.id == *id)
        {
            config.recovery.push((previous.clone(), graph.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn use_previous_release(config: &mut LaunchConfig) {
    use_retired_release(config, "v1");
}
#[cfg(test)]
pub(super) fn use_retired_release(config: &mut LaunchConfig, version: &str) {
    let release = config.runtime.release.trim_end_matches("v5").to_owned() + version;
    config.runtime.release = release.clone();
    config.runtime.project_sources = None;
    if matches!(version, "v3" | "v4") {
        for hook in &mut config.notification_webhooks {
            hook.previous.clear();
        }
    } else {
        config.notification_webhooks.clear();
        config
            .triggers
            .push(("notification-test".into(), Trigger::Webhook));
        config.triggered_workflows.push(TriggeredWorkflow {
            trigger: "notification-test".into(),
            target: None,
            workflow: "notification-batch".into(),
            translate: Ok,
        });
    }
    config.workflows = config
        .recovery
        .drain(..)
        .filter(|(r, _)| r == &release)
        .map(|(_, graph)| (graph.id.clone(), graph))
        .collect();
    config
        .tools
        .retain(|(id, _)| id != crate::deployment::constants::QUALIFY_LEAD);
    if version == "v4" {
        let selected = &mut config.runtime.selected;
        let key = crate::deployment::recovery::FUNCTION;
        selected.bodies.insert(
            key.into(),
            selected.prior_tools[&(release.clone(), key.into())].clone(),
        );
        config.tools.push((
            QUALIFY_LEAD.into(),
            selected.prior_tools[&(release, QUALIFY_LEAD.into())].clone(),
        ));
    } else {
        config
            .tools
            .push(crate::agent360_src::tools::qualify_lead::qualify_lead::register());
    }
    config.generation_only = config
        .retired_generation
        .drain(..)
        .filter(|(r, _)| r == &config.runtime.release)
        .map(|(_, g)| g)
        .collect();
}
