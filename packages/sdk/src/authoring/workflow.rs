use super::Named;
use crate::{Error, Graph, ProjectBindings, ProjectBuilder, ProjectResource, Result};
use serde::de::DeserializeOwned;
use std::{any::type_name, marker::PhantomData};

type Input = Option<Box<dyn std::any::Any>>;
pub(crate) type OptionalWorkflow = Box<dyn FnOnce(ProjectBuilder, Input) -> Result<ProjectBuilder>>;
type BuildGraph = Box<dyn FnOnce(&mut ProjectBindings<'_>, Input) -> Result<Graph>>;

/// One workflow declaration for prebuilt graphs and graphs with scoped resources.
/// Disabled declarations record their source but cannot acquire handles.
pub struct Workflow<I, O> {
    build: BuildGraph,
    disabled: Option<&'static str>,
    contract: PhantomData<fn(I) -> O>,
}
impl<I: DeserializeOwned + 'static, O: DeserializeOwned + 'static> Workflow<I, O> {
    pub fn ready(graph: Graph) -> Self {
        Self::deferred(move |_| Ok(graph))
    }
    pub fn deferred(
        build: impl FnOnce(&mut ProjectBindings<'_>) -> Result<Graph> + 'static,
    ) -> Self {
        Self {
            build: Box::new(move |b, _| build(b)),
            disabled: None,
            contract: PhantomData,
        }
    }
    /// No host input means no factory invocation, even for inspection.
    pub fn optional<T: 'static>(
        reason: &'static str,
        build: impl FnOnce(&mut ProjectBindings<'_>, T) -> Result<Graph> + 'static,
    ) -> Self {
        Self {
            disabled: Some(reason),
            build: Box::new(move |b, input| {
                let input = input
                    .and_then(|v| v.downcast::<T>().ok())
                    .ok_or_else(|| Error("incorrect workflow input type".into()))?;
                build(b, *input)
            }),
            contract: PhantomData,
        }
    }
}
impl<I: DeserializeOwned + 'static, O: DeserializeOwned + 'static> Named<Workflow<I, O>> {
    pub fn select_workflow(self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        if self.value.disabled.is_some() {
            let name = self.name;
            if builder
                .optional_workflows
                .insert(
                    name,
                    Box::new(move |builder, input| self.install(builder, input)),
                )
                .is_some()
            {
                return Err(Error(format!("duplicate optional workflow: {name}")));
            }
            return Ok(builder);
        }
        self.install(builder, None)
    }
    fn install(self, builder: ProjectBuilder, input: Input) -> Result<ProjectBuilder> {
        let Self {
            name,
            source,
            value,
        } = self;
        if let Some(reason) = value.disabled
            && input.is_none()
        {
            if reason.trim().is_empty() {
                return Err(Error("disabled workflow requires a reason".into()));
            }
            return Ok(builder.resource(
                ProjectResource::new("registration", name, source, serde_json::json!({}))
                    .read_only(reason),
            ));
        }
        Ok(builder.resource_workflow(
            move |bindings| {
                let graph = (value.build)(bindings, input)
                    .map_err(|e| Error(format!("workflow/{name}: {e}")))?;
                if graph.id != name
                    || graph.input.name != type_name::<I>()
                    || graph.output.name != type_name::<O>()
                {
                    return Err(Error(format!(
                        "workflow/{name}: identity or typed contract mismatch"
                    )));
                }
                Ok(graph)
            },
            source,
        ))
    }
}
