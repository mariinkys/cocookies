use std::{env, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub database: PathBuf,
    pub images: PathBuf,
    pub cookie_secure: bool,
    pub trust_proxy: bool,
    pub guest_access: bool,
    pub allow_registration: bool,
    pub login_attempts_per_minute: u32,
    pub ollama_url: Option<String>,
    pub ollama_model: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database: database_path(&var("DB_URL", "cocookies.db")),
            images: var("IMAGES_DIR", "images").into(),
            cookie_secure: flag("COOKIE_SECURE", false)?,
            trust_proxy: flag("TRUST_PROXY", false)?,
            guest_access: flag("GUEST_ACCESS", true)?,
            allow_registration: flag("ALLOW_REGISTRATION", true)?,
            login_attempts_per_minute: 10,
            ollama_url: Some(var("OLLAMA_URL", "")).filter(|url| !url.is_empty()),
            ollama_model: var("OLLAMA_MODEL", "gemma3:4b"),
        })
    }
}

fn var(name: &str, default: &str) -> String {
    env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_owned())
}

fn flag(name: &str, default: bool) -> anyhow::Result<bool> {
    match var(name, "").to_lowercase().as_str() {
        "" => Ok(default),
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        other => anyhow::bail!("{name} must be true or false, got '{other}'"),
    }
}

/// Also accepts the `jdbc:sqlite:` and `sqlite://` prefixes used by earlier versions.
fn database_path(value: &str) -> PathBuf {
    let path = value.trim().trim_start_matches("jdbc:");
    let path = path.trim_start_matches("sqlite:");
    path.strip_prefix("//").unwrap_or(path).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_legacy_database_urls() {
        let expected = PathBuf::from("/app/data/c.db");
        for url in [
            "/app/data/c.db",
            "jdbc:sqlite:/app/data/c.db",
            "sqlite:///app/data/c.db",
        ] {
            assert_eq!(database_path(url), expected);
        }
    }
}
