use leptos::prelude::*;

use crate::{error::AppError, i18n::use_texts};

#[component]
pub fn Field(
    label: &'static str,
    #[prop(optional)] hint: &'static str,
    children: Children,
) -> impl IntoView {
    view! {
        <label class="block">
            <span class="mb-1.5 block font-semibold">{label}</span>
            {children()}
            {(!hint.is_empty())
                .then(|| view! { <span class="mt-1 block text-sm text-muted">{hint}</span> })}
        </label>
    }
}

#[component]
pub fn ErrorMessage(#[prop(into)] error: Signal<Option<AppError>>) -> impl IntoView {
    let t = use_texts();
    view! {
        <div role="alert">
            {move || {
                error.get().map(|error| view! { <p class="message message-error">{t.error(&error)}</p> })
            }}
        </div>
    }
}

pub fn action_error<I, T>(action: Action<I, Result<T, AppError>>) -> Signal<Option<AppError>>
where
    I: Send + Sync + 'static,
    T: Clone + Send + Sync + 'static,
{
    Signal::derive(move || action.value().get().and_then(Result::err))
}

/// Loads the page from scratch, so everything reflects the new session.
pub fn go_to(path: &str) {
    let _ = window().location().set_href(path);
}
