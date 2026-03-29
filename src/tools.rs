use crate::mcp::{CallToolResult, ToolDefinition};
use anyhow::bail;
use serde_json::Value;

pub fn tool_definitions() -> Vec<ToolDefinition> {
    // Tools will be added in step 4
    vec![]
}

pub async fn handle_tool_call(
    _tool_name: &str,
    _args: &Value,
) -> anyhow::Result<CallToolResult> {
    bail!("No tools implemented yet")
}
