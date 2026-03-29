use crate::mcp::{CallToolResult, ContentItem, ToolDefinition};
use crate::telegram;
use anyhow::bail;
use grammers_client::Client;
use serde_json::Value;

pub fn tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "search_channels".into(),
            description: "Search for public Telegram channels and groups by keyword.".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Search query (min 4 characters)"
                    }
                },
                "required": ["query"]
            }),
        },
        ToolDefinition {
            name: "search_in_channel".into(),
            description: "Search messages within a specific Telegram channel. Does NOT require joining the channel for public channels.".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "channel": {
                        "type": "string",
                        "description": "Channel username (e.g. '@example' or 'example')"
                    },
                    "query": {
                        "type": "string",
                        "description": "Text to search for"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Max number of results (default: 10)",
                        "default": 10
                    },
                    "context": {
                        "type": "integer",
                        "description": "Number of messages to show before and after each match (default: 2)",
                        "default": 2
                    }
                },
                "required": ["channel", "query"]
            }),
        },
        ToolDefinition {
            name: "get_messages_context".into(),
            description: "Get messages around a specific message ID in a channel. Useful for reading conversation context.".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "channel": {
                        "type": "string",
                        "description": "Channel username (e.g. '@example' or 'example')"
                    },
                    "message_id": {
                        "type": "integer",
                        "description": "Message ID to center on"
                    },
                    "before": {
                        "type": "integer",
                        "description": "Number of messages before (default: 5)",
                        "default": 5
                    },
                    "after": {
                        "type": "integer",
                        "description": "Number of messages after (default: 5)",
                        "default": 5
                    }
                },
                "required": ["channel", "message_id"]
            }),
        },
        ToolDefinition {
            name: "get_profile".into(),
            description: "Get profile information for a Telegram user or channel.".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "username": {
                        "type": "string",
                        "description": "Username to look up (e.g. '@example' or 'example')"
                    }
                },
                "required": ["username"]
            }),
        },
        ToolDefinition {
            name: "join_channel".into(),
            description: "Join a public Telegram channel. Optionally add it to a folder.".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "channel": {
                        "type": "string",
                        "description": "Channel username (e.g. '@example' or 'example')"
                    },
                    "folder": {
                        "type": ["string", "null"],
                        "description": "Telegram folder name to add the channel to (default: 'MCP', null = no folder)",
                        "default": "MCP"
                    }
                },
                "required": ["channel"]
            }),
        },
    ]
}

pub async fn handle_tool_call(
    client: &Client,
    tool_name: &str,
    args: &Value,
) -> anyhow::Result<CallToolResult> {
    let text = match tool_name {
        "search_channels" => {
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            telegram::search_channels(client, query).await?
        }
        "search_in_channel" => {
            let channel = args
                .get("channel")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(10) as usize;
            let context = args
                .get("context")
                .and_then(|v| v.as_u64())
                .unwrap_or(2) as usize;
            telegram::search_in_channel(client, channel, query, limit, context).await?
        }
        "get_messages_context" => {
            let channel = args
                .get("channel")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let message_id = args
                .get("message_id")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            let before = args
                .get("before")
                .and_then(|v| v.as_u64())
                .unwrap_or(5) as usize;
            let after = args
                .get("after")
                .and_then(|v| v.as_u64())
                .unwrap_or(5) as usize;
            telegram::get_messages_context(client, channel, message_id, before, after).await?
        }
        "get_profile" => {
            let username = args
                .get("username")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            telegram::get_profile(client, username).await?
        }
        "join_channel" => {
            let channel = args
                .get("channel")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let folder = match args.get("folder") {
                Some(Value::Null) => None,
                Some(v) => v.as_str(),
                None => Some("MCP"),
            };
            telegram::join_channel(client, channel, folder).await?
        }
        _ => bail!("Unknown tool: {tool_name}"),
    };

    Ok(CallToolResult {
        content: vec![ContentItem::Text { text }],
        is_error: false,
    })
}
