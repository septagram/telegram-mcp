# Step 2: Authentication

- `auth.rs`: keyring read/write for api_id, api_hash, session
- `--auth` CLI: interactive flow with rpassword
  1. Print instructions for my.telegram.org
  2. Prompt api_id, api_hash (hidden)
  3. Store in keyring
  4. Connect grammers client, request login code
  5. Prompt for code (hidden), optional 2FA password
  6. Serialize session to keyring (base64)
- MCP mode: load credentials from keyring, reconnect with saved session
