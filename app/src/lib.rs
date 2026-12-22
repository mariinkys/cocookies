#![recursion_limit = "256"]

pub mod api;
#[cfg(feature = "ssr")]
pub mod backend;
mod components;
pub mod error;
pub mod i18n;
pub mod models;
mod pages;
pub mod preferences;

use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    SsrMode,
    components::{ParentRoute, Route, Router, Routes},
    path,
};

use components::{
    layout::{Footer, Header, PrivateArea},
    toast::{Toaster, Toasts},
};
use models::Session;
use pages::{
    account::AccountPage,
    auth::{LoginPage, RegisterPage},
    not_found::NotFound,
    recipe_edit::{EditRecipePage, NewRecipePage},
    recipe_list::{MyRecipesPage, SharedRecipesPage},
    recipe_view::RecipePage,
};

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang=preferences::current_lang().code() data-theme=preferences::current_theme()>
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <meta name="theme-color" content="#1d3fae" />
                <link rel="icon" href="/favicon.ico" sizes="32x32" />
                <link rel="icon" href="/logo.svg" type="image/svg+xml" />
                <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
                <link rel="manifest" href="/site.webmanifest" />
                <AutoReload options=options.clone() />
                <HydrationScripts options />
                <MetaTags />
            </head>
            <body>
                <App />
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    provide_context(preferences::current_lang());
    provide_context(Toaster::new());
    provide_context(RwSignal::new(
        SharedValue::new(request_session).into_inner(),
    ));

    view! {
        <Stylesheet id="leptos" href="/pkg/cocookies.css" />
        <Title formatter=page_title />
        <Router>
            <Header />
            <main class="mx-auto w-full max-w-6xl flex-1 px-4 pt-12 pb-16 sm:px-6">
                <Routes fallback=NotFound>
                    <ParentRoute path=path!("") view=PrivateArea ssr=SsrMode::Async>
                        <Route path=path!("") view=MyRecipesPage ssr=SsrMode::Async />
                        <Route path=path!("account") view=AccountPage ssr=SsrMode::Async />
                        <Route path=path!("recipes/new") view=NewRecipePage ssr=SsrMode::Async />
                        <Route
                            path=path!("recipes/:id/edit")
                            view=EditRecipePage
                            ssr=SsrMode::Async
                        />
                    </ParentRoute>
                    <Route path=path!("shared") view=SharedRecipesPage ssr=SsrMode::Async />
                    <Route path=path!("recipes/:id") view=RecipePage ssr=SsrMode::Async />
                    <Route path=path!("login") view=LoginPage ssr=SsrMode::Async />
                    <Route path=path!("register") view=RegisterPage ssr=SsrMode::Async />
                </Routes>
            </main>
            <Footer />
            <Toasts />
        </Router>
    }
}

#[cfg(feature = "ssr")]
fn request_session() -> Session {
    use_context::<http::request::Parts>()
        .and_then(|request| request.extensions.get().cloned())
        .unwrap_or_default()
}

#[cfg(not(feature = "ssr"))]
fn request_session() -> Session {
    Session::default()
}

/// leptos_meta does not escape the title when it renders on the server.
fn page_title(title: String) -> String {
    if title.is_empty() {
        return "Cocookies".to_owned();
    }
    let title = if cfg!(feature = "ssr") {
        title.replace('&', "&amp;").replace('<', "&lt;")
    } else {
        title
    };
    format!("{title} | Cocookies")
}
