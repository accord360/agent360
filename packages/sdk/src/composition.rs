//! Explicit, application-owned reusable components.
use crate::{JsonSchema, Result, Tool, inferred_tool};
pub use agent360_core::composition::*;
use serde::{Serialize, de::DeserializeOwned};
use std::sync::Arc;

/// A typed function remains directly callable. Constructing one registers nothing.
pub struct Function<I, O> {
    pub(crate) name: String,
    description: String,
    run: Arc<dyn Fn(I) -> Result<O> + Send + Sync>,
}
impl<I: DeserializeOwned + JsonSchema + 'static, O: Serialize + JsonSchema + 'static>
    Function<I, O>
{
    pub fn new(
        name: &str,
        description: &str,
        handler: impl Fn(I) -> Result<O> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            run: Arc::new(handler),
        }
    }
    pub fn call(&self, input: I) -> Result<O> {
        (self.run)(input)
    }
    pub fn as_tool(&self, alias: &str) -> (String, Arc<dyn Tool>) {
        let handler = self.run.clone();
        inferred_tool(alias, &self.description, move |input| handler(input))
    }
}
