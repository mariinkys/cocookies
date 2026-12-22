use leptos::prelude::*;
#[cfg(not(feature = "ssr"))]
use web_sys::wasm_bindgen::JsCast;

use crate::i18n::Lang;

pub const THEMES: [&str; 3] = ["system", "light", "dark"];

#[cfg(feature = "ssr")]
fn request_headers() -> http::HeaderMap {
    use_context::<http::request::Parts>()
        .map(|parts| parts.headers)
        .unwrap_or_default()
}

#[cfg(feature = "ssr")]
pub fn current_lang() -> Lang {
    lang_from_headers(&request_headers())
}

#[cfg(feature = "ssr")]
pub fn lang_from_headers(headers: &http::HeaderMap) -> Lang {
    let accepted = headers
        .get(http::header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok());
    let code = crate::backend::auth::read_cookie(headers, "lang").or(accepted);
    Lang::parse(code.unwrap_or_default())
}

#[cfg(feature = "ssr")]
pub fn current_theme() -> &'static str {
    let headers = request_headers();
    let saved = crate::backend::auth::read_cookie(&headers, "theme").unwrap_or_default();
    THEMES
        .into_iter()
        .find(|theme| *theme == saved)
        .unwrap_or(THEMES[0])
}

#[cfg(not(feature = "ssr"))]
fn html_attribute(name: &str) -> String {
    document()
        .document_element()
        .and_then(|html| html.get_attribute(name))
        .unwrap_or_default()
}

#[cfg(not(feature = "ssr"))]
pub fn current_lang() -> Lang {
    Lang::parse(&html_attribute("lang"))
}

#[cfg(not(feature = "ssr"))]
pub fn current_theme() -> &'static str {
    let current = html_attribute("data-theme");
    THEMES
        .into_iter()
        .find(|theme| *theme == current)
        .unwrap_or(THEMES[0])
}

#[cfg(feature = "ssr")]
pub fn save_preference(_name: &str, _value: &str) {}

#[cfg(not(feature = "ssr"))]
pub fn save_preference(name: &str, value: &str) {
    let cookie = format!("{name}={value}; Path=/; Max-Age=31536000; SameSite=Lax");
    let _ = document()
        .unchecked_into::<web_sys::HtmlDocument>()
        .set_cookie(&cookie);
}

pub fn set_theme(theme: &str) {
    save_preference("theme", theme);
    if let Some(html) = document().document_element() {
        let _ = html.set_attribute("data-theme", theme);
    }
}

pub fn set_lang(lang: &str) {
    save_preference("lang", lang);
    let _ = window().location().reload();
}
