//! Function-attached authoring macros. See the repository's docs/AUTHORING.md.
//!
//! Handlers stay ordinary callable functions. Only explicitly registered
//! companions enter an application. Input and successful output must implement
//! JsonSchema, with Serde bounds required by the chosen execution adapter.
//!
//! Invalid signatures produce compile errors at the declaration:
//!
//! ```compile_fail
//! #[agent360_sdk::tool]
//! async fn bad(input: u32) -> agent360_sdk::Result<u32> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::step]
//! fn bad<T>(input: T) -> agent360_sdk::Result<T> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::tool]
//! fn bad(input: &str) -> agent360_sdk::Result<String> { Ok(input.into()) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::workflow]
//! fn bad(input: u32) -> u32 { input }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::agent]
//! fn bad(input: String) -> agent360_sdk::Result<String> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::tool(typo = "wrong")]
//! fn bad(input: u32) -> agent360_sdk::Result<u32> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! struct NoSchema;
//! #[agent360_sdk::tool]
//! fn bad(input: NoSchema) -> agent360_sdk::Result<NoSchema> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::step]
//! fn bad(input: u32, context: &str) -> agent360_sdk::Result<u32> { Ok(input) }
//! ```
//! Registration also rejects missing arguments and incompatible providers:
//!
//! ```compile_fail
//! let _ = agent360_sdk::typed_tool!("missing-handler", "Missing handler");
//! ```
//!
//! ```compile_fail
//! let _ = agent360_sdk::agent_registration!("bad-provider", "Instructions", "fixture", std::sync::Arc::new(()), []);
//! ```
//!
//! Named arguments require owned identifiers.
//! ```compile_fail
//! #[agent360_sdk::tool(args)]
//! fn borrowed(text: &str) -> u32 { text.len() as u32 }
//! ```
//! ```compile_fail
//! #[agent360_sdk::tool(args)]
//! fn destructure((x, y): (i32, i32)) -> i32 { x + y }
//! ```
pub use agent360_macros::{agent, agent_registration, step, tool, typed_tool, workflow};
