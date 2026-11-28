//! Agent360-owned bounded model/tool loop; no persistence or recovery claims.
use agent360_contracts::{
    Error, Message, ModelProvider, ModelRequest, ModelResponse, Result, Role, Tool,
};
use agent360_sdk::Agent;

pub fn execute(
    agent: &Agent,
    provider: &dyn ModelProvider,
    tools: &[&dyn Tool],
    input: &str,
) -> Result<String> {
    let definitions: Vec<_> = tools.iter().map(|tool| tool.definition()).collect();
    for (index, definition) in definitions.iter().enumerate() {
        if definitions[..index]
            .iter()
            .any(|other| other.name == definition.name)
        {
            return Err(Error(format!("duplicate tool: {}", definition.name)));
        }
    }
    let mut request = ModelRequest {
        model: agent.model.clone(),
        messages: vec![
            Message {
                role: Role::System,
                content: agent.instructions.clone(),
                tool_name: None,
            },
            Message {
                role: Role::User,
                content: input.into(),
                tool_name: None,
            },
        ],
        tools: definitions,
        extensions: Default::default(),
    };
    for _ in 0..agent.max_model_calls {
        match provider.complete(&request)? {
            ModelResponse::Text { text } => return Ok(text),
            ModelResponse::ToolCall { name, arguments } => {
                let index = request
                    .tools
                    .iter()
                    .position(|tool| tool.name == name)
                    .ok_or_else(|| Error(format!("unknown tool: {name}")))?;
                request.messages.push(Message {
                    role: Role::Assistant,
                    content: arguments.to_string(),
                    tool_name: Some(name.clone()),
                });
                let output = tools[index].invoke(arguments)?;
                request.messages.push(Message {
                    role: Role::Tool,
                    content: output.to_string(),
                    tool_name: Some(name),
                });
            }
        }
    }
    Err(Error("model call limit reached".into()))
}
