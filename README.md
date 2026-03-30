# telegram-mcp

A lightweight [MCP](https://modelcontextprotocol.io/) server that gives [Claude Code](https://claude.ai/code) the ability to search and read public Telegram channels and groups.

Built in Rust. Communicates over stdio (JSON-RPC). Uses [grammers](https://github.com/Lonami/grammers) (MTProto) to talk to Telegram's API directly — no bots, no intermediaries.

## What it does

Five tools are exposed to Claude Code:

- **search_channels** — Find public Telegram channels and groups by keyword.
- **search_in_channel** — Search messages within a specific channel. Supports context (N messages before/after each hit). Does **not** require joining the channel.
- **get_messages_context** — Read messages around a specific message ID. Useful for following conversation threads.
- **get_profile** — Get info about a user, group, or channel.
- **join_channel** — Join a public channel (optionally into a Telegram folder).

## Prerequisites

- A **Telegram account** (regular user account, not a bot).
- **Telegram API credentials** (`api_id` and `api_hash`) — get them at [my.telegram.org](https://my.telegram.org).
- **Claude Code** installed.

## Installing Rust

If you don't have Rust installed yet:

1. Install [rustup](https://rustup.rs/) (the Rust toolchain manager):
   - **Windows**: Download and run `rustup-init.exe` from https://rustup.rs
   - **macOS/Linux**: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`

2. Install the nightly toolchain (this project requires it):
   ```bash
   rustup toolchain install nightly
   ```

3. Verify it works:
   ```bash
   rustc +nightly --version
   cargo +nightly --version
   ```

The project includes a `rust-toolchain.toml` that automatically selects nightly when you build.

## Building

```bash
git clone https://github.com/septagram/telegram-mcp.git
cd telegram-mcp
cargo build --release
```

The binary lands at `target/release/telegram-mcp.exe` (Windows) or `target/release/telegram-mcp` (Linux/macOS).

## Installing

The easiest way to put it on your PATH:

```bash
cargo install --path .
```

This copies the binary to `~/.cargo/bin/`, which should already be on your PATH if you installed Rust via rustup.

## Authentication

Before using the MCP server, you need to authenticate with your Telegram account:

```bash
telegram-mcp --auth
```

This will:
1. Prompt for your API ID and API hash (from [my.telegram.org](https://my.telegram.org))
2. Prompt for your phone number
3. Send a login code to your Telegram app
4. Prompt for the code (and 2FA password if enabled)
5. Save the session locally

Credentials are stored in `~/.telegram-mcp/`:
- `config.json` — API ID and API hash (app identifiers, not secrets)
- `session.db` — Telegram session with auth keys (**this is the sensitive file** — treat it like a login token)

You only need to authenticate once. The session persists across restarts.

## Registering with Claude Code

```bash
telegram-mcp --register
```

This adds a `telegram` entry to `~/.claude.json`. **Restart Claude Code after registering** for the tools to appear.

To remove it:

```bash
telegram-mcp --unregister
```

### Manual registration

If `--register` doesn't work, edit `~/.claude.json` directly:

```json
{
  "mcpServers": {
    "telegram": {
      "type": "stdio",
      "command": "telegram-mcp",
      "args": []
    }
  }
}
```

Then restart Claude Code.

## Usage

Once authenticated, registered, and Claude Code is restarted, the tools are available in conversation. Some examples:

- *"Search Telegram for channels about EMDR therapy"*
- *"Search @somechannel for messages about topic X"*
- *"Read the messages around message ID 1234 in @somechannel"*
- *"What is the profile of @someuser?"*
- *"Join @somechannel"*

Claude will pick the right tool and parameters automatically.

## Rate limits

Telegram has rate limits on API calls. The grammers library handles `FloodWait` errors automatically — it sleeps for the requested duration (up to 60 seconds) and retries. If the wait is longer, the error is returned to Claude as a tool error (no crash).

For typical usage (searching a few channels, reading messages), you're unlikely to hit any limits. Avoid running hundreds of search queries in rapid succession.

## Configuration

| Environment variable | Default | Description |
|---------------------|---------|-------------|
| `RUST_LOG` | `telegram_mcp=info` | Log level (tracing). Logs go to stderr, never stdout. |

## License

[MIT](LICENSE)
