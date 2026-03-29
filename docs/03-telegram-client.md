# Step 3: Telegram Client Wrapper

- `telegram.rs`: struct wrapping grammers `Client`
- `connect(api_id, api_hash, session)` — from saved session, no login
- `search_channels(query)` — find public channels
- `search_in_channel(channel, query, limit, context)` — search messages + N context msgs
- `get_messages_context(channel, message_id, before, after)` — read around a message
- `get_profile(username)` — user or channel info
- `join_channel(username, folder)` — join + optional folder placement
- FloodWait: rely on grammers built-in auto-sleep, catch propagated errors gracefully
