# Step 4: MCP Tool Definitions & Handlers

Wire telegram.rs methods to MCP tools in tools.rs:

1. `search_channels` — { query: string }
2. `search_in_channel` — { channel: string, query: string, limit?: 20, context?: 2 }
3. `get_messages_context` — { channel: string, message_id: number, before?: 5, after?: 5 }
4. `get_profile` — { username: string }
5. `join_channel` — { channel: string, folder?: "MCP" (default), null = no folder }

Each tool returns CallToolResult with text content.
Error handling: catch all errors, return is_error=true with message (never crash).
