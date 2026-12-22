use leptos::prelude::*;
use leptos_meta::Title;

use crate::i18n::use_texts;

#[component]
pub fn NotFound() -> impl IntoView {
    let t = use_texts();
    #[cfg(feature = "ssr")]
    if let Some(response) = use_context::<leptos_axum::ResponseOptions>() {
        response.set_status(http::StatusCode::NOT_FOUND);
    }
    view! {
        <Title text=t.not_found_title />
        <section class="py-16 text-center">
            <h1 class="page-title">{t.not_found_title}</h1>
            <p class="mt-3 mb-8 text-lg text-muted">{t.not_found_hint}</p>
            <a href="/" class="button button-primary">
                {t.go_home}
            </a>
        </section>
    }
}
