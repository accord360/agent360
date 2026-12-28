use crate::{
    Contract, Effect, Error, Input, IsolatedStep, JsonSchema, Node, ProjectBuilder, ProjectSource,
    Result, TypedIsolatedStep, TypedStep, TypedTask,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

/// Reusable synchronous logic. Selection, placement and isolated tests are independent.
pub struct WorkflowStep<I, O> {
    name: &'static str,
    description: &'static str,
    handler: fn(I) -> Result<O>,
    isolated: Option<agent360_core::IsolatedHandler>,
    effect: Effect,
    approval: bool,
}

#[doc(hidden)]
pub fn isolated_call<I: DeserializeOwned, O: Serialize>(
    input: Value,
    handler: fn(I) -> Result<O>,
) -> Result<Value> {
    let input =
        serde_json::from_value(input).map_err(|_| Error("invalid isolated input".into()))?;
    serde_json::to_value(handler(input)?).map_err(|_| Error("invalid isolated output".into()))
}

impl<
    I: DeserializeOwned + JsonSchema + 'static,
    O: DeserializeOwned + Serialize + JsonSchema + 'static,
> WorkflowStep<I, O>
{
    pub fn new(name: &'static str, description: &'static str, handler: fn(I) -> Result<O>) -> Self {
        Self {
            name,
            description,
            handler,
            isolated: None,
            effect: Effect::Pure,
            approval: false,
        }
    }
    pub fn effect(mut self, minimum: Effect) -> Self {
        self.effect = minimum;
        self
    }
    pub fn require_approval(mut self) -> Self {
        self.approval = true;
        self
    }
    #[doc(hidden)]
    pub fn isolated_test(mut self, handler: agent360_core::IsolatedHandler) -> Self {
        self.isolated = Some(handler);
        self
    }
    pub fn select(self, builder: ProjectBuilder, source: ProjectSource) -> ProjectBuilder {
        let mut body =
            super::Tool::new(self.name, self.description, self.handler).effect(self.effect);
        if self.approval {
            body = body.require_approval();
        }
        builder.select_step_body(
            body.registration(),
            source,
            std::any::TypeId::of::<(I, O)>() == std::any::TypeId::of::<(String, String)>(),
        )
    }
    /// Build the node at its consumer. Only a pure placement permits an isolated test.
    pub fn placement(self, effect: Effect) -> TypedStep<I, O> {
        let test = self
            .isolated
            .filter(|_| !self.approval && self.effect == Effect::Pure);
        match (test, effect) {
            (Some(test), Effect::Pure) => TypedStep::bound(
                self.name,
                TypedIsolatedStep(
                    IsolatedStep(test),
                    Contract::typed::<I>(),
                    Contract::typed::<O>(),
                ),
                effect,
            ),
            _ => TypedStep::bound(self.name, TypedTask::new(self.handler), effect),
        }
        .definition(self.name)
    }
    pub fn after_previous(self, effect: Effect) -> Node {
        let mut node = self.placement(effect).into_node();
        node.input = Input::Previous;
        node
    }
}

/// Bind a typed local handler to the capabilities captured by this placement.
/// Every external operation and effect must be declared by its owner.
pub fn scoped_step<I, O>(
    name: &str,
    effect: Effect,
    references: Vec<crate::ComponentCall>,
    handler: impl Fn(I, &crate::StepContext<'_>) -> Result<O> + Send + Sync + 'static,
) -> TypedStep<I, O>
where
    I: DeserializeOwned + 'static,
    O: Serialize + DeserializeOwned + 'static,
{
    TypedStep::bound(
        name,
        ScopedHandler {
            references,
            handler,
            signature: std::marker::PhantomData,
        },
        effect,
    )
}
struct ScopedHandler<I, O, F> {
    references: Vec<crate::ComponentCall>,
    handler: F,
    signature: std::marker::PhantomData<fn(I) -> O>,
}
impl<I, O, F> crate::GraphTask for ScopedHandler<I, O, F>
where
    I: DeserializeOwned + 'static,
    O: Serialize + DeserializeOwned + 'static,
    F: Fn(I, &crate::StepContext<'_>) -> Result<O> + Send + Sync + 'static,
{
    fn references(&self) -> Vec<crate::ComponentCall> {
        self.references.clone()
    }
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        (
            Some(std::any::type_name::<I>()),
            Some(std::any::type_name::<O>()),
        )
    }
    fn execute(
        &self,
        input: Value,
        host: &dyn crate::StepHost,
        ctx: &crate::Invocation,
    ) -> Result<crate::TaskOutcome> {
        ctx.check_control()?;
        let value =
            serde_json::from_value(input).map_err(|_| Error("invalid typed step input".into()))?;
        let output = (self.handler)(value, &crate::StepContext::new(host, ctx, &self.references))?;
        ctx.check_control()?;
        serde_json::to_value(output)
            .map(crate::TaskOutcome::Completed)
            .map_err(|_| Error("invalid typed step output".into()))
    }
}
