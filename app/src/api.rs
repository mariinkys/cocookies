use leptos::{
    prelude::*,
    server_fn::codec::{Json, MultipartData, MultipartFormData},
};

use crate::{
    error::AppError,
    models::{Label, LabelKind, Recipe, RecipeDetails, RecipePage, RecipeQuery, User},
};

#[cfg(feature = "ssr")]
mod context {
    use http::{HeaderValue, header, request::Parts};
    use leptos::prelude::*;
    use leptos_axum::ResponseOptions;

    use crate::{
        backend::{
            AppState,
            auth::{self, Account},
        },
        error::AppError,
    };

    pub fn state() -> AppState {
        expect_context()
    }

    pub fn request() -> Parts {
        expect_context()
    }

    pub async fn account() -> Result<Option<Account>, AppError> {
        auth::current_account(&state(), &request().headers).await
    }

    pub async fn reader_id() -> Result<Option<String>, AppError> {
        auth::reader_id(&state(), &request().headers).await
    }

    pub async fn require_account() -> Result<Account, AppError> {
        account().await?.ok_or(AppError::Unauthorized)
    }

    pub fn limit_attempts() -> Result<(), AppError> {
        let state = state();
        state
            .login_limiter
            .check(auth::client_ip(&state, &request()))
    }

    pub fn set_cookie(cookie: HeaderValue) {
        expect_context::<ResponseOptions>().append_header(header::SET_COOKIE, cookie);
    }

    pub fn start_session(token: &str) {
        let state = state();
        auth::warn_about_insecure_cookie(&state, &request().headers);
        set_cookie(auth::session_cookie(&state, token));
    }

    pub fn end_session() {
        set_cookie(auth::expired_cookie(&state()));
    }
}

#[cfg(feature = "ssr")]
use {
    crate::backend::{auth, import, recipes},
    context::*,
};

#[server]
pub async fn login(email: String, password: String) -> Result<(), AppError> {
    limit_attempts()?;
    let token = auth::login(&state(), &email, password).await?;
    start_session(&token);
    Ok(())
}

#[server]
pub async fn register(
    name: String,
    email: String,
    password: String,
    confirmation: String,
) -> Result<(), AppError> {
    limit_attempts()?;
    if !state().config.allow_registration {
        return Err(AppError::RegistrationClosed);
    }
    if password != confirmation {
        return Err(AppError::PasswordMismatch);
    }
    let token = auth::register(&state(), &name, &email, password).await?;
    start_session(&token);
    Ok(())
}

#[server]
pub async fn logout() -> Result<(), AppError> {
    auth::logout(&state(), &request().headers).await?;
    end_session();
    Ok(())
}

#[server]
pub async fn logout_everywhere() -> Result<(), AppError> {
    let account = require_account().await?;
    auth::logout_everywhere(&state(), &account).await?;
    end_session();
    Ok(())
}

#[server]
pub async fn update_profile(name: String, email: String) -> Result<User, AppError> {
    let account = require_account().await?;
    auth::update_profile(&state(), &account, &name, &email).await
}

#[server]
pub async fn change_password(
    current: String,
    password: String,
    confirmation: String,
) -> Result<(), AppError> {
    limit_attempts()?;
    let account = require_account().await?;
    if password != confirmation {
        return Err(AppError::PasswordMismatch);
    }
    let token = auth::change_password(&state(), account, current, password).await?;
    start_session(&token);
    Ok(())
}

#[server]
pub async fn delete_account(password: String) -> Result<(), AppError> {
    limit_attempts()?;
    let account = require_account().await?;
    auth::delete_account(&state(), account, password).await?;
    end_session();
    Ok(())
}

#[server(input = Json)]
pub async fn list_recipes(query: RecipeQuery) -> Result<RecipePage, AppError> {
    let user_id = reader_id().await?;
    recipes::list(&state().db, user_id.as_deref(), &query).await
}

#[server]
pub async fn get_recipe(id: String) -> Result<RecipeDetails, AppError> {
    let user_id = reader_id().await?;
    recipes::get(&state().db, user_id.as_deref(), &id).await
}

#[server(input = MultipartFormData)]
pub async fn save_recipe(data: MultipartData) -> Result<String, AppError> {
    let account = require_account().await?;
    let state = state();

    let mut form = data.into_inner().ok_or(AppError::Internal)?;
    let (mut id, mut recipe, mut photo) = (None, None, None);
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| AppError::InvalidPhoto)?
    {
        let name = field.name().unwrap_or_default().to_owned();
        let content = field.bytes().await.map_err(|_| AppError::InvalidPhoto)?;
        match name.as_str() {
            "id" => id = Some(String::from_utf8_lossy(&content).into_owned()),
            "recipe" => {
                let content = serde_json::from_slice(&content);
                recipe = Some(content.map_err(AppError::internal)?);
            }
            "photo" if !content.is_empty() => photo = Some(content.to_vec()),
            _ => {}
        }
    }
    let recipe = recipe.ok_or(AppError::Internal)?;
    recipes::save(&state, &account.id, id, recipe, photo).await
}

#[server]
pub async fn delete_recipe(id: String) -> Result<(), AppError> {
    let account = require_account().await?;
    recipes::delete(&state(), &account.id, &id).await
}

#[server]
pub async fn list_labels(kind: LabelKind) -> Result<Vec<Label>, AppError> {
    let account = require_account().await?;
    recipes::labels(&state().db, &account.id, kind).await
}

#[server]
pub async fn delete_label(kind: LabelKind, name: String) -> Result<(), AppError> {
    let account = require_account().await?;
    recipes::delete_label(&state().db, &account.id, kind, &name).await
}

#[server(input = MultipartFormData)]
pub async fn import_recipe(data: MultipartData) -> Result<Recipe, AppError> {
    require_account().await?;
    let state = state();
    let ollama_url = state.config.ollama_url.as_deref();
    let ollama_url = ollama_url.ok_or(AppError::ImportDisabled)?;
    let lang = crate::preferences::current_lang();

    let mut form = data.into_inner().ok_or(AppError::Internal)?;
    let mut source = None;
    while let Ok(Some(field)) = form.next_field().await {
        let name = field.name().unwrap_or_default().to_owned();
        let content = field.bytes().await.map_err(|_| AppError::ImportSource)?;
        if content.is_empty() {
            continue;
        }
        source = Some(match name.as_str() {
            "url" => import::from_url(&state, &String::from_utf8_lossy(&content)).await?,
            _ => import::from_file(content.to_vec()).await?,
        });
    }
    import::extract(
        &state,
        ollama_url,
        source.ok_or(AppError::ImportSource)?,
        lang,
    )
    .await
}
