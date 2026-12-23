use std::{env, path::PathBuf};

#[derive(Clone)]
pub struct Config {
    pub database: PathBuf,
    pub images: PathBuf,
    pub cookie_secure: bool,
    pub trust_proxy: bool,
    pub guest_access: bool,
    pub allow_registration: bool,
    pub login_attempts_per_minute: u32,
    pub ai: Option<AiConfig>,
}

#[derive(Clone)]
pub enum AiConfig {
    Claude {
        key: String,
        model: String,
    },
    OpenAi {
        url: String,
        key: String,
        model: String,
    },
    Ollama {
        url: String,
        model: String,
        text_model: String,
    },
}

impl AiConfig {
    /// The first service with its variables set is the one in use.
    fn from_env() -> anyhow::Result<Option<Self>> {
        let claude_key = var("ANTHROPIC_API_KEY", "");
        let openai_key = var("OPENAI_API_KEY", "");
        let ollama_url = var("OLLAMA_URL", "");
        if !claude_key.is_empty() {
            Ok(Some(Self::Claude {
                key: claude_key,
                model: var("ANTHROPIC_MODEL", "claude-opus-5-6"),
            }))
        } else if !openai_key.is_empty() {
            let model = var("OPENAI_MODEL", "");
            anyhow::ensure!(!model.is_empty(), "OPENAI_API_KEY needs an OPENAI_MODEL");
            Ok(Some(Self::OpenAi {
                url: address(var("OPENAI_URL", "https://api.openai.com/v1")),
                key: openai_key,
                model,
            }))
        } else if !ollama_url.is_empty() {
            let model = var("OLLAMA_MODEL", "gemma3:4b");
            Ok(Some(Self::Ollama {
                url: address(ollama_url),
                text_model: var("OLLAMA_TEXT_MODEL", &model),
                model,
            }))
        } else {
            Ok(None)
        }
    }

    /// Who gets what people import.
    pub fn service(&self) -> String {
        match self {
            Self::Claude { .. } => "Claude".to_owned(),
            Self::OpenAi { url, .. } if url.contains("//api.openai.com/") => "OpenAI".to_owned(),
            Self::OpenAi { url, .. } => url.split('/').nth(2).unwrap_or(url).to_owned(),
            Self::Ollama { .. } => "Ollama".to_owned(),
        }
    }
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
            ai: AiConfig::from_env()?,
        })
    }
}

fn var(name: &str, default: &str) -> String {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

fn address(url: String) -> String {
    url.trim_end_matches('/').to_owned()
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

    #[test]
    fn names_the_ai_service() {
        let openai = |url: &str| AiConfig::OpenAi {
            url: url.into(),
            key: String::new(),
            model: String::new(),
        };
        assert_eq!(openai("https://api.openai.com/v1").service(), "OpenAI");
        assert_eq!(
            openai("https://ai.example.com/v1").service(),
            "ai.example.com"
        );
    }
}
