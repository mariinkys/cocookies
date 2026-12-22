use leptos::server_fn::{
    codec::JsonEncoding,
    error::{FromServerFnError, ServerFnErrorErr},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[error("{self:?}")]
pub enum AppError {
    Unauthorized,
    NotFound,
    InvalidCredentials,
    WrongPassword,
    EmailTaken,
    RegistrationClosed,
    TooManyAttempts,
    InvalidName,
    InvalidEmail,
    InvalidPassword,
    PasswordMismatch,
    InvalidTitle,
    InvalidServings,
    InvalidImageUrl,
    InvalidNumber,
    MissingIngredients,
    MissingSteps,
    TooLong,
    ImportDisabled,
    ImportSource,
    ImportUnreadable,
    ImportUnavailable,
    Connection,
    Internal,
}

impl FromServerFnError for AppError {
    type Encoder = JsonEncoding;

    fn from_server_fn_error(error: ServerFnErrorErr) -> Self {
        match error {
            ServerFnErrorErr::Request(_) | ServerFnErrorErr::Response(_) => Self::Connection,
            _ => Self::Internal,
        }
    }
}

#[cfg(feature = "ssr")]
impl AppError {
    pub fn internal(error: impl std::fmt::Display) -> Self {
        tracing::error!(%error, "internal error");
        Self::Internal
    }
}

#[cfg(feature = "ssr")]
impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::internal(error)
    }
}
