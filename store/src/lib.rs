//! Saved login (credentials + session) shared by `webetu` and `webetud`.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use webetu_wrapper::prelude::{WebetuClient, WebetuSession};

/// Saved login. Stored as plain text JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub session: Option<WebetuSession>,
}

/// `<config dir>/webetu` (`~/.config/webetu` on Linux).
pub fn config_dir() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("could not determine the config directory")?
        .join("webetu"))
}

/// `$WEBETU_CONFIG`, or `<config dir>/webetu/config.json`.
pub fn path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("WEBETU_CONFIG") {
        return Ok(PathBuf::from(path));
    }
    Ok(config_dir()?.join("config.json"))
}

pub fn load() -> Result<Option<Config>> {
    let path = path()?;
    match fs::read_to_string(&path) {
        Ok(text) => {
            let config = serde_json::from_str(&text).with_context(|| {
                format!(
                    "{} is not valid; delete it or run `webetu login` again",
                    path.display()
                )
            })?;
            Ok(Some(config))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

pub fn save(config: &Config) -> Result<()> {
    let path = path()?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }

    let text = serde_json::to_string_pretty(config)?;

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options
        .open(&path)
        .with_context(|| format!("writing {}", path.display()))?;
    file.write_all(text.as_bytes())
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

/// Returns `true` if a file was deleted.
pub fn delete() -> Result<bool> {
    let path = path()?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("deleting {}", path.display())),
    }
}

/// Reuses the saved session while its token is valid, otherwise logs in again
/// with the saved credentials and saves the new session.
pub async fn connect_saved(config: &mut Config, relogin: bool) -> Result<WebetuClient> {
    let mut client = WebetuClient::new(&config.username, &config.password)
        .await
        .context("could not reach Webetu")?;

    if !relogin {
        if let Some(session) = config.session.clone().filter(|s| !s.is_expired()) {
            client.restore_session(session);
            return Ok(client);
        }
    }

    eprintln!("Logging in...");
    client.login().await.context("login failed")?;

    config.session = client.session();
    save(config)?;
    Ok(client)
}

/// Loads the saved login and connects with it.
pub async fn connect_from_file(relogin: bool) -> Result<WebetuClient> {
    let mut config =
        load()?.context("not logged in: run `webetu login <user> <pass>` first")?;
    connect_saved(&mut config, relogin).await
}
