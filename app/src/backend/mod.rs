pub mod auth;
pub mod config;
pub mod db;
pub mod fetch;
pub mod images;
pub mod import;
pub mod pdf;
pub mod rate_limit;
pub mod recipes;

use std::{sync::Arc, time::Duration};

use sqlx::SqlitePool;
use tokio::sync::Semaphore;

use config::Config;
use rate_limit::RateLimiter;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub ollama: reqwest::Client,
    pub login_limiter: Arc<RateLimiter>,
    pub import_slots: Arc<Semaphore>,
    pub image_slots: Arc<Semaphore>,
    pub pdf_slots: Arc<Semaphore>,
}

impl AppState {
    pub async fn new(config: Config) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&config.images)?;
        Ok(Self {
            db: db::connect(&config.database).await?,
            http: fetch::public_client()?,
            ollama: reqwest::Client::builder()
                .timeout(Duration::from_secs(300))
                .build()?,
            login_limiter: Arc::new(RateLimiter::new(config.login_attempts_per_minute)),
            import_slots: Arc::new(Semaphore::new(2)),
            image_slots: Arc::new(Semaphore::new(1)),
            pdf_slots: Arc::new(Semaphore::new(2)),
            config: Arc::new(config),
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub struct TestState {
        pub state: AppState,
        folder: std::path::PathBuf,
    }

    impl TestState {
        pub async fn new() -> Self {
            let folder = std::env::temp_dir().join(format!("cocookies-{}", uuid::Uuid::new_v4()));
            let config = Config {
                database: folder.join("test.db"),
                images: folder.join("images"),
                cookie_secure: false,
                ..Config::from_env().unwrap()
            };
            Self {
                state: AppState::new(config).await.unwrap(),
                folder,
            }
        }
    }

    impl Drop for TestState {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
}
