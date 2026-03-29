#![feature(
    str_as_str,
    error_generic_member_access,
    custom_inner_attributes,
    proc_macro_hygiene,
    const_option_ops,
    try_blocks,
    min_specialization,
)]

mod auth;
mod mcp;
mod setup;
mod telegram;
mod tools;

use grammers_client::Client;
use mcp::{
    CallToolResult, ContentItem, InitializeResult, JsonRpcRequest, JsonRpcResponse,
    ServerCapabilities, ServerInfo, ToolsCapability, ToolsListResult,
};
use serde_json::Value;
use std::io::Write;
use tokio::io::{AsyncBufReadExt, BufReader};
use tracing::{debug, error, info, warn};

fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--register") => return setup::register_mcp(),
        Some("--unregister") => return setup::unregister_mcp(),
        Some("--auth") => {
            let rt = tokio::runtime::Runtime::new()?;
            return rt.block_on(auth::interactive_auth());
        }
        _ => {}
    }
    serve()
}

#[tokio::main]
async fn serve() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "telegram_mcp=info".parse().unwrap()),
        )
        .init();

    info!("Starting telegram-mcp server");

    // Connect to Telegram
    let (client, _pool_task) = match auth::connect().await {
        Ok(pair) => {
            info!("Connected to Telegram");
            pair
        }
        Err(e) => {
            warn!("Failed to connect to Telegram: {e:#}");
            warn!("Tools will return errors until authentication is set up.");
            warn!("Run `telegram-mcp --auth` to authenticate.");
            // We still start the MCP server so Claude Code sees the tools,
            // but every tool call will fail with a helpful error.
            return serve_without_client().await;
        }
    };

    let stdin = tokio::io::stdin();
    let reader = BufReader::new(stdin);
    let mut lines = reader.lines();

    while let Some(line) = lines.next_line().await? {
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }

        debug!(raw = %line, "Received");

        let request: JsonRpcRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                let resp = JsonRpcResponse::error(None, -32700, format!("Parse error: {e}"));
                send_response(&resp);
                continue;
            }
        };

        let response = handle_request(Some(&client), &request).await;
        if let Some(resp) = response {
            send_response(&resp);
        }
    }

    info!("stdin closed, shutting down");
    Ok(())
}

/// Run the MCP server without a Telegram connection.
/// Tools are listed but all calls return an auth error.
async fn serve_without_client() -> anyhow::Result<()> {
    let stdin = tokio::io::stdin();
    let reader = BufReader::new(stdin);
    let mut lines = reader.lines();

    while let Some(line) = lines.next_line().await? {
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }

        let request: JsonRpcRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                let resp = JsonRpcResponse::error(None, -32700, format!("Parse error: {e}"));
                send_response(&resp);
                continue;
            }
        };

        let response = handle_request(None, &request).await;
        if let Some(resp) = response {
            send_response(&resp);
        }
    }

    Ok(())
}

async fn handle_request(
    client: Option<&Client>,
    req: &JsonRpcRequest,
) -> Option<JsonRpcResponse> {
    let id = req.id.clone();

    match req.method.as_str() {
        // ── Lifecycle ──────────────────────────────────────────────────
        "initialize" => {
            let result = InitializeResult {
                protocol_version: "2024-11-05".into(),
                capabilities: ServerCapabilities {
                    tools: ToolsCapability {},
                },
                server_info: ServerInfo {
                    name: "telegram-mcp".into(),
                    version: env!("CARGO_PKG_VERSION").into(),
                },
            };
            Some(JsonRpcResponse::success(
                id,
                serde_json::to_value(result).unwrap(),
            ))
        }

        "notifications/initialized" => {
            info!("Client initialized");
            None
        }

        // ── Tools ──────────────────────────────────────────────────────
        "tools/list" => {
            let result = ToolsListResult {
                tools: tools::tool_definitions(),
            };
            Some(JsonRpcResponse::success(
                id,
                serde_json::to_value(result).unwrap(),
            ))
        }

        "tools/call" => {
            let params = req.params.as_ref().cloned().unwrap_or(Value::Null);
            let tool_name = params
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("");
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or(Value::Object(Default::default()));

            info!(tool = %tool_name, "Tool call");

            let Some(client) = client else {
                let error_result = CallToolResult {
                    content: vec![ContentItem::Text {
                        text: "Error: Not connected to Telegram. Run `telegram-mcp --auth` to authenticate, then restart Claude Code.".into(),
                    }],
                    is_error: true,
                };
                return Some(JsonRpcResponse::success(
                    id,
                    serde_json::to_value(error_result).unwrap(),
                ));
            };

            match tools::handle_tool_call(client, tool_name, &arguments).await {
                Ok(result) => Some(JsonRpcResponse::success(
                    id,
                    serde_json::to_value(result).unwrap(),
                )),
                Err(e) => {
                    error!(tool = %tool_name, error = %e, "Tool call failed");
                    let error_result = CallToolResult {
                        content: vec![ContentItem::Text {
                            text: format!("Error: {e:#}"),
                        }],
                        is_error: true,
                    };
                    Some(JsonRpcResponse::success(
                        id,
                        serde_json::to_value(error_result).unwrap(),
                    ))
                }
            }
        }

        // ── Unknown ────────────────────────────────────────────────────
        method => {
            debug!(method, "Unknown method");
            if id.is_none() || id.as_ref() == Some(&Value::Null) {
                None
            } else {
                Some(JsonRpcResponse::error(
                    id,
                    -32601,
                    format!("Method not found: {method}"),
                ))
            }
        }
    }
}

fn send_response(resp: &JsonRpcResponse) {
    let json = serde_json::to_string(resp).expect("Failed to serialize response");
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{json}").expect("Failed to write to stdout");
    stdout.flush().expect("Failed to flush stdout");
    debug!(json = %json, "Sent");
}
