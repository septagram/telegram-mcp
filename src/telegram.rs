use anyhow::{Context, Result, bail};
use grammers_client::Client;
use grammers_session::types::PeerRef;

/// Resolve a "@username" or "username" to a PeerRef.
pub async fn resolve(client: &Client, channel: &str) -> Result<PeerRef> {
    let username = channel.strip_prefix('@').unwrap_or(channel);
    let peer = client
        .resolve_username(username)
        .await
        .context("Failed to resolve username")?
        .with_context(|| format!("No channel/user found for @{username}"))?;
    Ok(peer.to_ref().await.context("Failed to get peer ref")?)
}

/// Search for public channels/groups by keyword.
pub async fn search_channels(client: &Client, query: &str) -> Result<String> {
    let results = client
        .search_peer(query, 20)
        .await
        .context("Failed to search peers")?;

    if results.is_empty() {
        return Ok("No channels found.".into());
    }

    let mut out = String::new();
    for item in &results {
        let peer = item.peer();
        let name = peer.name().unwrap_or("(no name)");
        let username = peer.username().map_or(String::new(), |u| format!(" @{u}"));
        out.push_str(&format!("- {name}{username}\n"));
    }
    Ok(out)
}

/// Search messages in a specific channel with optional context.
pub async fn search_in_channel(
    client: &Client,
    channel: &str,
    query: &str,
    limit: usize,
    context_count: usize,
) -> Result<String> {
    let peer = resolve(client, channel).await?;

    let mut search = client.search_messages(peer.clone()).query(query);
    let mut results = Vec::new();

    for _ in 0..limit {
        match search.next().await {
            Ok(Some(msg)) => results.push(msg),
            Ok(None) => break,
            Err(e) => bail!("Search error: {e}"),
        }
    }

    if results.is_empty() {
        return Ok(format!("No messages found for '{query}'."));
    }

    let mut out = String::new();

    for msg in &results {
        // Fetch context messages around the hit
        if context_count > 0 {
            let msg_id = msg.id();
            let before_ids: Vec<i32> = ((msg_id - context_count as i32)..msg_id).collect();
            let after_ids: Vec<i32> = ((msg_id + 1)..=(msg_id + context_count as i32)).collect();

            let mut all_ids = before_ids;
            all_ids.push(msg_id);
            all_ids.extend(after_ids);

            match client.get_messages_by_id(peer.clone(), &all_ids).await {
                Ok(context_msgs) => {
                    out.push_str(&format!("--- Match (msg {msg_id}) with context ---\n"));
                    for ctx_msg in context_msgs.into_iter().flatten() {
                        format_message(&mut out, &ctx_msg, ctx_msg.id() == msg_id);
                    }
                    out.push('\n');
                }
                Err(_) => {
                    // Fallback: just show the match
                    out.push_str(&format!("--- Match (msg {msg_id}) ---\n"));
                    format_message(&mut out, msg, true);
                    out.push('\n');
                }
            }
        } else {
            format_message(&mut out, msg, true);
        }
    }

    Ok(out)
}

/// Get messages around a specific message ID.
pub async fn get_messages_context(
    client: &Client,
    channel: &str,
    message_id: i32,
    before: usize,
    after: usize,
) -> Result<String> {
    let peer = resolve(client, channel).await?;

    let start = message_id - before as i32;
    let end = message_id + after as i32;
    let ids: Vec<i32> = (start..=end).collect();

    let messages = client
        .get_messages_by_id(peer, &ids)
        .await
        .context("Failed to get messages")?;

    let mut out = String::new();
    for msg in messages.into_iter().flatten() {
        format_message(&mut out, &msg, msg.id() == message_id);
    }

    if out.is_empty() {
        out = "No messages found at this ID.".into();
    }

    Ok(out)
}

/// Get profile info for a user or channel.
pub async fn get_profile(client: &Client, username: &str) -> Result<String> {
    let username = username.strip_prefix('@').unwrap_or(username);
    let peer = client
        .resolve_username(username)
        .await
        .context("Failed to resolve username")?
        .with_context(|| format!("No user/channel found for @{username}"))?;

    let mut out = String::new();
    let name = peer.name().unwrap_or("(no name)");
    let uname = peer.username().map_or(String::new(), |u| format!("@{u}"));

    use grammers_client::peer::Peer;
    match &peer {
        Peer::User(user) => {
            let last = user.last_name().unwrap_or("");
            let bot = if user.is_bot() { " [BOT]" } else { "" };
            out.push_str(&format!("User: {name} {last}{bot}\n"));
            out.push_str(&format!("Username: {uname}\n"));
            out.push_str(&format!("ID: {}\n", user.id().bare_id()));
        }
        Peer::Group(group) => {
            let title = group.title().unwrap_or(name);
            out.push_str(&format!("Group: {title}\n"));
            out.push_str(&format!("Username: {uname}\n"));
            out.push_str(&format!("ID: {}\n", group.id().bare_id()));
        }
        Peer::Channel(channel) => {
            let title = channel.title();
            out.push_str(&format!("Channel: {title}\n"));
            out.push_str(&format!("Username: {uname}\n"));
            out.push_str(&format!("ID: {}\n", channel.id().bare_id()));
        }
    }

    Ok(out)
}

/// Join a channel and optionally add to a Telegram folder.
pub async fn join_channel(
    client: &Client,
    channel: &str,
    _folder: Option<&str>,
) -> Result<String> {
    let peer = resolve(client, channel).await?;

    client
        .join_chat(peer)
        .await
        .context("Failed to join channel")?;

    // TODO: Folder management via messages.updateDialogFilter (step 5 or later)
    // For now, just join the channel.

    Ok(format!("Joined {channel} successfully."))
}

fn format_message(out: &mut String, msg: &grammers_client::message::Message, is_match: bool) {
    let marker = if is_match { ">>>" } else { "   " };
    let date = msg.date().format("%Y-%m-%d %H:%M");
    let sender_name = msg
        .sender()
        .and_then(|p| p.name().map(String::from))
        .unwrap_or_else(|| "?".into());
    let text = msg.text();
    let truncated = if text.len() > 500 {
        let end = text.floor_char_boundary(500);
        format!("{}…", &text[..end])
    } else {
        text.to_string()
    };
    out.push_str(&format!(
        "{marker} [{date}] {sender_name} (id:{id}): {truncated}\n",
        id = msg.id()
    ));
}
