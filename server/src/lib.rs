#![recursion_limit = "256"]

use app::{
    App,
    backend::{AppState, auth, config::AiConfig, pdf, recipes},
    error::AppError,
    models::Session,
    preferences::lang_from_headers,
    shell,
};
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{Path, Request, State},
    http::{
        HeaderMap, HeaderName, HeaderValue, Method, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, CONTENT_TYPE,
            REFERRER_POLICY, STRICT_TRANSPORT_SECURITY, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
        },
    },
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use http_body_util::Limited;
use leptos::{nonce::use_nonce, prelude::*};
use leptos_axum::{
    LeptosRoutes, ResponseOptions, file_and_error_handler_with_context, generate_route_list,
};
use tower_http::{
    compression::CompressionLayer, csrf::CsrfLayer, set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

const MAX_BODY_BYTES: usize = 1024 * 1024;
const MAX_UPLOAD_BYTES: usize = 21 * 1024 * 1024;

pub fn router(state: AppState, options: LeptosOptions) -> Router {
    let context = {
        let state = state.clone();
        move || {
            provide_context(state.clone());
            set_content_security_policy();
        }
    };
    let api = Router::new()
        .route("/health", get(health))
        .route("/recipes/{id}/pdf", get(download_pdf))
        .route("/images/{name}", get(show_image))
        .with_state(state.clone());
    let pages = Router::new()
        .leptos_routes_with_context(&options, generate_route_list(App), context.clone(), {
            let options = options.clone();
            move || shell(options.clone())
        })
        .fallback(file_and_error_handler_with_context(context, shell))
        .layer(middleware::from_fn(finish_page))
        .layer(middleware::from_fn_with_state(state.clone(), load_session))
        .with_state(options);

    let mut router =
        pages
            .merge(api)
            .route(
                "/sharedrecipes",
                get(|| async { Redirect::permanent("/shared") }),
            )
            .route(
                "/recipes/{id}/view",
                get(|Path(id): Path<String>| async move {
                    Redirect::permanent(&format!("/recipes/{id}"))
                }),
            )
            .layer(middleware::from_fn(limit_body))
            .layer(CsrfLayer::new())
            .layer(CompressionLayer::new())
            .layer(header(X_CONTENT_TYPE_OPTIONS, "nosniff"))
            .layer(header(X_FRAME_OPTIONS, "DENY"))
            .layer(header(REFERRER_POLICY, "same-origin"));
    if state.config.cookie_secure {
        router = router.layer(header(STRICT_TRANSPORT_SECURITY, "max-age=31536000"));
    }
    router.layer(TraceLayer::new_for_http())
}

fn header(name: HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}

/// Only scripts carrying the nonce of this response can run.
fn set_content_security_policy() {
    let (Some(nonce), Some(response)) = (use_nonce(), use_context::<ResponseOptions>()) else {
        return;
    };
    let live_reload = if cfg!(debug_assertions) { " ws:" } else { "" };
    let policy = format!(
        "default-src 'self'; \
         script-src 'nonce-{nonce}' 'strict-dynamic' 'wasm-unsafe-eval'; \
         connect-src 'self'{live_reload}; \
         img-src 'self' data: blob:; \
         object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
    );
    if let Ok(policy) = HeaderValue::from_str(&policy) {
        response.insert_header(CONTENT_SECURITY_POLICY, policy);
    }
}

async fn load_session(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    let Ok(account) = auth::current_account(&state, request.headers()).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    request.extensions_mut().insert(Session {
        user: account.map(Into::into),
        guest_access: state.config.guest_access,
        allow_registration: state.config.allow_registration,
        ai_service: state.config.ai.as_ref().map(AiConfig::service),
    });
    next.run(request).await
}

/// Leptos 0.8 can lock a thread forever when a visitor leaves while their page is being rendered,
/// so pages are always rendered to the end.
async fn finish_page(request: Request, next: Next) -> Response {
    if request.method() != Method::GET {
        return next.run(request).await;
    }
    let page = tokio::spawn(async move {
        let (parts, body) = next.run(request).await.into_parts();
        let kind = parts.headers.get(CONTENT_TYPE);
        if kind.is_none_or(|kind| !kind.as_bytes().starts_with(b"text/html")) {
            return Ok(Response::from_parts(parts, body));
        }
        let page = to_bytes(body, usize::MAX).await?;
        Ok::<_, axum::Error>(Response::from_parts(parts, page.into()))
    });
    match page.await {
        Ok(Ok(page)) => page,
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn limit_body(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let is_upload = ["/api/import_recipe", "/api/save_recipe"]
        .iter()
        .any(|upload| path.starts_with(upload));
    let max = if is_upload {
        MAX_UPLOAD_BYTES
    } else {
        MAX_BODY_BYTES
    };
    next.run(request.map(|body| Body::new(Limited::new(body, max))))
        .await
}

async fn health(State(state): State<AppState>) -> StatusCode {
    if state.db.acquire().await.is_ok() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

async fn download_pdf(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    match recipe_pdf(&state, &id, &headers).await {
        Ok(pdf) => {
            let headers = [
                (CONTENT_TYPE, "application/pdf"),
                (
                    CONTENT_DISPOSITION,
                    "attachment; filename=\"cocookies.pdf\"",
                ),
            ];
            (headers, pdf).into_response()
        }
        Err(AppError::Unauthorized) => Redirect::to("/login").into_response(),
        Err(AppError::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn show_image(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Response {
    match recipe_image(&state, &name, &headers).await {
        Ok(image) => {
            let headers = [
                (CONTENT_TYPE, "image/jpeg"),
                (CACHE_CONTROL, "private, max-age=31536000, immutable"),
            ];
            (headers, image).into_response()
        }
        Err(AppError::Internal) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn recipe_image(
    state: &AppState,
    name: &str,
    headers: &HeaderMap,
) -> Result<Vec<u8>, AppError> {
    let user_id = auth::reader_id(state, headers).await?;
    recipes::image(state, user_id.as_deref(), name).await
}

async fn recipe_pdf(state: &AppState, id: &str, headers: &HeaderMap) -> Result<Vec<u8>, AppError> {
    let user_id = auth::reader_id(state, headers).await?;
    let details = recipes::get(&state.db, user_id.as_deref(), id).await?;
    pdf::render(state, details.recipe, lang_from_headers(headers)).await
}
