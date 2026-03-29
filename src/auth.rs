use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use grammers_client::Client;
use grammers_client::SignInError;
use grammers_mtsender::SenderPool;
use grammers_session::storages::SqliteSession;

const KEYRING_SERVICE: &str = "telegram-mcp";

/// Where the SQLite session file lives.
fn session_path() -> Result<PathBuf> {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .context("Neither USERPROFILE nor HOME is set")?;
    let dir = PathBuf::from(home).join(".telegram-mcp");
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create {}", dir.display()))?;
    Ok(dir.join("session.db"))
}

/// Store api_id and api_hash in the OS keyring.
fn store_credentials(api_id: &str, api_hash: &str) -> Result<()> {
    let kr_id = keyring::Entry::new(KEYRING_SERVICE, "api_id")?;
    kr_id.set_password(api_id)?;
    let kr_hash = keyring::Entry::new(KEYRING_SERVICE, "api_hash")?;
    kr_hash.set_password(api_hash)?;
    Ok(())
}

/// Load api_id and api_hash from the OS keyring.
pub fn load_credentials() -> Result<(i32, String)> {
    let kr_id = keyring::Entry::new(KEYRING_SERVICE, "api_id")?;
    let api_id: i32 = kr_id
        .get_password()
        .context("api_id not found in keyring — run `telegram-mcp --auth` first")?
        .parse()
        .context("api_id in keyring is not a valid integer")?;
    let kr_hash = keyring::Entry::new(KEYRING_SERVICE, "api_hash")?;
    let api_hash = kr_hash
        .get_password()
        .context("api_hash not found in keyring — run `telegram-mcp --auth` first")?;
    Ok((api_id, api_hash))
}

/// Connect to Telegram using a saved session. Returns (Client, pool runner task handle).
/// The caller must tokio::spawn the runner.
pub async fn connect() -> Result<(Client, tokio::task::JoinHandle<()>)> {
    let (api_id, _api_hash) = load_credentials()?;
    let path = session_path()?;

    if !path.exists() {
        bail!(
            "No session file at {} — run `telegram-mcp --auth` first",
            path.display()
        );
    }

    let session = Arc::new(SqliteSession::open(path.to_str().unwrap()).await?);

    let SenderPool {
        runner,
        updates: _updates,
        handle,
    } = SenderPool::new(Arc::clone(&session), api_id);

    let client = Client::new(handle);
    let pool_task = tokio::spawn(async move { runner.run().await });

    if !client.is_authorized().await? {
        bail!("Session exists but is not authorized — run `telegram-mcp --auth` again");
    }

    Ok((client, pool_task))
}

/// Interactive authentication flow.
pub async fn interactive_auth() -> Result<()> {
    eprintln!("=== Telegram MCP Authentication ===");
    eprintln!();
    eprintln!("You need a Telegram API ID and API Hash.");
    eprintln!("Get them at: https://my.telegram.org");
    eprintln!("  1. Log in with your phone number");
    eprintln!("  2. Go to 'API development tools'");
    eprintln!("  3. Create an application (any name/description)");
    eprintln!("  4. Copy the api_id (number) and api_hash (hex string)");
    eprintln!();

    // Prompt for API credentials
    let api_id_str = rpassword::prompt_password("API ID: ")?;
    let api_id: i32 = api_id_str.trim().parse().context("API ID must be a number")?;
    let api_hash = rpassword::prompt_password("API Hash: ")?;
    let api_hash = api_hash.trim().to_string();

    // Store in keyring
    store_credentials(&api_id.to_string(), &api_hash)?;
    eprintln!("Credentials stored in OS keyring.");

    // Connect
    let path = session_path()?;
    let session = Arc::new(SqliteSession::open(path.to_str().unwrap()).await?);

    let SenderPool {
        runner,
        updates: _updates,
        handle,
    } = SenderPool::new(Arc::clone(&session), api_id);

    let client = Client::new(handle.clone());
    let _pool_task = tokio::spawn(async move { runner.run().await });

    if client.is_authorized().await? {
        eprintln!("Already authorized! Session is valid.");
        handle.quit();
        return Ok(());
    }

    // Request login code
    let phone = rpassword::prompt_password("Phone number (international format, e.g. +1234567890): ")?;
    let phone = phone.trim().to_string();

    eprintln!("Requesting login code...");
    let token = client
        .request_login_code(&phone, &api_hash)
        .await
        .context("Failed to request login code")?;

    let code = rpassword::prompt_password("Login code (check your Telegram app): ")?;
    let code = code.trim().to_string();

    // Sign in
    match client.sign_in(&token, &code).await {
        Ok(user) => {
            let name = user.first_name().unwrap_or("(no name)");
            eprintln!("Signed in as {name}!");
        }
        Err(SignInError::PasswordRequired(password_token)) => {
            let hint = password_token.hint().unwrap_or("(no hint)");
            eprintln!("2FA password required. Hint: {hint}");
            let password = rpassword::prompt_password("2FA Password: ")?;

            match client.check_password(password_token, password.trim().as_bytes()).await {
                Ok(user) => {
                    let name = user.first_name().unwrap_or("(no name)");
                    eprintln!("Signed in as {name}!");
                }
                Err(SignInError::InvalidPassword(_)) => {
                    bail!("Invalid 2FA password");
                }
                Err(e) => bail!("2FA sign-in failed: {e}"),
            }
        }
        Err(SignInError::InvalidCode) => {
            bail!("Invalid login code. Please try again.");
        }
        Err(SignInError::SignUpRequired) => {
            bail!("This phone number has no Telegram account. Sign up with an official client first.");
        }
        Err(e) => bail!("Sign-in failed: {e}"),
    }

    eprintln!("Session saved to {}", path.display());
    eprintln!("You can now use telegram-mcp as an MCP server.");

    handle.quit();
    Ok(())
}
