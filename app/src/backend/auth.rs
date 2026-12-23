use std::{
    net::{IpAddr, SocketAddr},
    sync::{LazyLock, Once},
};

use axum::extract::ConnectInfo;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use http::{HeaderMap, HeaderValue, header, request::Parts};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, SqlitePool};

use super::{AppState, images};
use crate::{
    error::AppError,
    models::{User, validate_password, validate_profile},
};

const BCRYPT_COST: u32 = 12;
const SESSION_DAYS: u32 = 30;
const IDLE_DAYS: u32 = 14;
const MAX_FAILED_LOGINS: u32 = 5;

static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| bcrypt::hash("cocookies", BCRYPT_COST).unwrap_or_default());

#[derive(Debug, Clone, FromRow)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub email: String,
    password: String,
}

#[derive(FromRow)]
struct ActiveSession {
    #[sqlx(flatten)]
    account: Account,
    needs_refresh: bool,
}

impl From<Account> for User {
    fn from(account: Account) -> Self {
        Self {
            name: account.name,
            email: account.email,
        }
    }
}

pub async fn register(
    state: &AppState,
    name: &str,
    email: &str,
    password: String,
) -> Result<String, AppError> {
    let (name, email) = (name.trim(), email.trim());
    validate_profile(name, email)?;
    validate_password(&password)?;

    let id = uuid::Uuid::new_v4().to_string();
    let hash = hash_password(password).await?;
    sqlx::query("INSERT INTO users (id, name, email, password) VALUES (?, ?, ?, ?)")
        .bind(&id)
        .bind(name)
        .bind(email)
        .bind(hash)
        .execute(&state.db)
        .await
        .map_err(email_taken)?;
    create_session(&state.db, &id).await
}

pub async fn login(state: &AppState, email: &str, password: String) -> Result<String, AppError> {
    let account: Option<Account> = sqlx::query_as(
        "SELECT id, name, email, password FROM users
         WHERE email = ?
           AND (locked_until IS NULL OR locked_until <= strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
    )
    .bind(email.trim())
    .fetch_optional(&state.db)
    .await?;

    // Unknown accounts take as long as known ones, so timing does not reveal which exist.
    let Some(account) = account else {
        verify_password(password, DUMMY_HASH.clone()).await?;
        return Err(AppError::InvalidCredentials);
    };

    if !verify_password(password, account.password).await? {
        record_failed_login(&state.db, &account.id).await?;
        return Err(AppError::InvalidCredentials);
    }

    sqlx::query("UPDATE users SET failed_login_attempts = 0, locked_until = NULL WHERE id = ?")
        .bind(&account.id)
        .execute(&state.db)
        .await?;
    create_session(&state.db, &account.id).await
}

async fn record_failed_login(db: &SqlitePool, user_id: &str) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE users SET
            failed_login_attempts = (failed_login_attempts + 1) % ?1,
            locked_until = CASE WHEN failed_login_attempts + 1 >= ?1
                THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+15 minutes') END
         WHERE id = ?2",
    )
    .bind(MAX_FAILED_LOGINS)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn update_profile(
    state: &AppState,
    account: &Account,
    name: &str,
    email: &str,
) -> Result<User, AppError> {
    let (name, email) = (name.trim(), email.trim());
    validate_profile(name, email)?;
    sqlx::query(
        "UPDATE users SET name = ?, email = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?",
    )
    .bind(name)
    .bind(email)
    .bind(&account.id)
    .execute(&state.db)
    .await
    .map_err(email_taken)?;
    Ok(User {
        name: name.to_owned(),
        email: email.to_owned(),
    })
}

pub async fn change_password(
    state: &AppState,
    account: Account,
    current: String,
    new: String,
) -> Result<String, AppError> {
    validate_password(&new)?;
    confirm_password(&account, current).await?;
    sqlx::query("UPDATE users SET password = ? WHERE id = ?")
        .bind(hash_password(new).await?)
        .bind(&account.id)
        .execute(&state.db)
        .await?;
    logout_everywhere(state, &account).await?;
    create_session(&state.db, &account.id).await
}

/// For whoever runs the server. Returns a temporary password and unlocks the account.
pub async fn reset_password(state: &AppState, email: &str) -> Result<String, AppError> {
    let password = random_text::<12>()?;
    let user_id: String = sqlx::query_scalar(
        "UPDATE users SET password = ?, failed_login_attempts = 0, locked_until = NULL
         WHERE email = ? RETURNING id",
    )
    .bind(hash_password(password.clone()).await?)
    .bind(email.trim())
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
    close_sessions(&state.db, &user_id).await?;
    Ok(password)
}

pub async fn delete_account(
    state: &AppState,
    account: Account,
    password: String,
) -> Result<(), AppError> {
    confirm_password(&account, password).await?;
    let images: Vec<String> =
        sqlx::query_scalar("SELECT image FROM recipes WHERE user_id = ? AND image IS NOT NULL")
            .bind(&account.id)
            .fetch_all(&state.db)
            .await?;
    sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(&account.id)
        .execute(&state.db)
        .await?;
    for name in images {
        images::remove(state, &name).await;
    }
    Ok(())
}

async fn confirm_password(account: &Account, password: String) -> Result<(), AppError> {
    if verify_password(password, account.password.clone()).await? {
        Ok(())
    } else {
        Err(AppError::WrongPassword)
    }
}

async fn create_session(db: &SqlitePool, user_id: &str) -> Result<String, AppError> {
    let token = random_text::<32>()?;

    sqlx::query(
        "DELETE FROM sessions
         WHERE expires_at <= strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
            OR last_used_at <= strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?)",
    )
    .bind(format!("-{IDLE_DAYS} days"))
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at, last_used_at)
         VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?),
                 strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
    )
    .bind(hash_token(&token))
    .bind(user_id)
    .bind(format!("+{SESSION_DAYS} days"))
    .execute(db)
    .await?;
    Ok(token)
}

pub async fn logout(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    if let Some(token) = session_token(state, headers) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(hash_token(token))
            .execute(&state.db)
            .await?;
    }
    Ok(())
}

pub async fn logout_everywhere(state: &AppState, account: &Account) -> Result<(), AppError> {
    close_sessions(&state.db, &account.id).await
}

async fn close_sessions(db: &SqlitePool, user_id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Fails when visitors without an account cannot read recipes.
pub async fn reader_id(state: &AppState, headers: &HeaderMap) -> Result<Option<String>, AppError> {
    let user_id = current_account(state, headers)
        .await?
        .map(|account| account.id);
    if user_id.is_none() && !state.config.guest_access {
        return Err(AppError::Unauthorized);
    }
    Ok(user_id)
}

pub async fn current_account(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<Account>, AppError> {
    let Some(token) = session_token(state, headers) else {
        return Ok(None);
    };
    let token_hash = hash_token(token);
    let session: Option<ActiveSession> = sqlx::query_as(
        "SELECT u.id, u.name, u.email, u.password,
                s.last_used_at <= strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 hour') AS needs_refresh
         FROM sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ?
           AND s.expires_at > strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
           AND s.last_used_at > strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?)",
    )
    .bind(&token_hash)
    .bind(format!("-{IDLE_DAYS} days"))
    .fetch_optional(&state.db)
    .await?;

    if session
        .as_ref()
        .is_some_and(|session| session.needs_refresh)
    {
        sqlx::query(
            "UPDATE sessions SET last_used_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE token_hash = ?",
        )
        .bind(&token_hash)
        .execute(&state.db)
        .await?;
    }
    Ok(session.map(|session| session.account))
}

/// The `__Host-` prefix makes browsers refuse the cookie unless it came from this exact host over
/// HTTPS.
fn cookie_name(state: &AppState) -> &'static str {
    if state.config.cookie_secure {
        "__Host-session"
    } else {
        "session"
    }
}

/// The cookie travels unprotected if the app is served over HTTPS without saying so.
pub fn warn_about_insecure_cookie(state: &AppState, headers: &HeaderMap) {
    static WARNING: Once = Once::new();
    let is_https = [header::ORIGIN.as_str(), "x-forwarded-proto"]
        .iter()
        .filter_map(|name| headers.get(*name)?.to_str().ok())
        .any(|value| value.starts_with("https"));
    if is_https && !state.config.cookie_secure {
        WARNING.call_once(|| {
            tracing::warn!("the app is served over HTTPS: set COOKIE_SECURE=true");
        });
    }
}

pub fn session_cookie(state: &AppState, token: &str) -> HeaderValue {
    build_cookie(state, token, SESSION_DAYS * 24 * 60 * 60)
}

pub fn expired_cookie(state: &AppState) -> HeaderValue {
    build_cookie(state, "", 0)
}

fn build_cookie(state: &AppState, value: &str, max_age: u32) -> HeaderValue {
    let name = cookie_name(state);
    let secure = if state.config.cookie_secure {
        "; Secure"
    } else {
        ""
    };
    format!("{name}={value}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
        .parse()
        .expect("session tokens are URL-safe")
}

pub fn read_cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

fn session_token<'a>(state: &AppState, headers: &'a HeaderMap) -> Option<&'a str> {
    read_cookie(headers, cookie_name(state))
}

/// Behind a proxy only the last `X-Forwarded-For` entry is trusted: clients can forge the others.
pub fn client_ip(state: &AppState, parts: &Parts) -> IpAddr {
    let forwarded = || {
        let value = parts
            .headers
            .get_all("x-forwarded-for")
            .iter()
            .next_back()?;
        value.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()
    };
    let direct = || {
        let ConnectInfo(address) = parts.extensions.get::<ConnectInfo<SocketAddr>>()?;
        Some(address.ip())
    };
    let trusted = state.config.trust_proxy.then(forwarded).flatten();
    trusted.or_else(direct).unwrap_or([0, 0, 0, 0].into())
}

fn random_text<const BYTES: usize>() -> Result<String, AppError> {
    let mut bytes = [0; BYTES];
    getrandom::fill(&mut bytes).map_err(AppError::internal)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn hash_token(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token))
}

async fn hash_password(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || bcrypt::hash(password, BCRYPT_COST))
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)
}

async fn verify_password(password: String, hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || bcrypt::verify(password, &hash).unwrap_or(false))
        .await
        .map_err(AppError::internal)
}

fn email_taken(error: sqlx::Error) -> AppError {
    match error.as_database_error() {
        Some(e) if e.is_unique_violation() => AppError::EmailTaken,
        _ => error.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::tests::TestState;

    #[tokio::test]
    async fn sessions_expire_when_they_are_not_used() {
        let test = TestState::new().await;
        let state = &test.state;
        let token = register(state, "Ana", "ana@example.com", "password1".into())
            .await
            .unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, format!("session={token}").parse().unwrap());

        for (last_used, is_active) in [("-13 days", true), ("-1 minute", true), ("-15 days", false)]
        {
            sqlx::query(
                "UPDATE sessions SET last_used_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?)",
            )
            .bind(last_used)
            .execute(&state.db)
            .await
            .unwrap();
            let account = current_account(state, &headers).await.unwrap();
            assert_eq!(account.is_some(), is_active, "{last_used}");

            let used_now: bool = sqlx::query_scalar(
                "SELECT last_used_at > strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-10 seconds') FROM sessions",
            )
            .fetch_one(&state.db)
            .await
            .unwrap();
            assert_eq!(used_now, last_used == "-13 days");
        }
    }

    #[tokio::test]
    async fn a_forgotten_password_can_be_replaced() {
        let test = TestState::new().await;
        let state = &test.state;
        let ana = "ana@example.com";
        for email in [ana, "eva@example.com"] {
            let token = register(state, "Ana", email, "password1".into()).await;
            assert!(token.is_ok());
        }
        for _ in 0..MAX_FAILED_LOGINS {
            assert!(login(state, ana, "wrong".into()).await.is_err());
        }

        let password = reset_password(state, ana).await.unwrap();
        let open_sessions: u32 = sqlx::query_scalar("SELECT count(*) FROM sessions")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(open_sessions, 1);
        assert!(login(state, ana, "password1".into()).await.is_err());
        assert!(login(state, ana, password).await.is_ok());
        let unknown = reset_password(state, "nobody@example.com").await;
        assert_eq!(unknown, Err(AppError::NotFound));
    }
}
