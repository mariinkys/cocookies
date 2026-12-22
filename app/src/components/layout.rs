use leptos::prelude::*;
use leptos_router::components::{A, Outlet, Redirect};

use crate::{
    components::icon::{self as icons, Icon},
    i18n::use_texts,
    models::Session,
};

pub fn use_session() -> RwSignal<Session> {
    expect_context()
}

#[component]
pub fn PrivateArea() -> impl IntoView {
    if use_session().read_untracked().user.is_some() {
        view! { <Outlet /> }.into_any()
    } else {
        view! { <Redirect path="/login" /> }.into_any()
    }
}

#[component]
pub fn Header() -> impl IntoView {
    let t = use_texts();
    let is_signed_in = use_session().read_untracked().user.is_some();
    let links = if is_signed_in {
        view! {
            <nav class="nav-bar">
                <NavLink href="/" label=t.my_recipes icon=icons::BOOK />
                <NavLink href="/shared" label=t.shared icon=icons::PEOPLE />
                <NavLink href="/account" label=t.account icon=icons::PERSON />
                <NavLink href="/recipes/new" label=t.new_recipe icon=icons::PLUS class="nav-new" />
            </nav>
        }
        .into_any()
    } else {
        view! {
            <A href="/login" attr:class="button button-butter">
                {t.login}
            </A>
        }
        .into_any()
    };
    view! {
        <header class="lid">
            <div class="mx-auto flex max-w-6xl items-center justify-between px-4 pt-3 pb-2 sm:px-6 sm:pt-4 sm:pb-3">
                <A href="/" attr:class="flex items-center gap-2.5 no-underline">
                    <img src="/logo.svg" alt="" width="46" height="46" />
                    <span class="font-display text-3xl text-butter">"Cocookies"</span>
                </A>
                {links}
            </div>
        </header>
    }
}

#[component]
fn NavLink(
    href: &'static str,
    label: &'static str,
    icon: &'static str,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    view! {
        <A href exact=true attr:class=format!("nav-link {class}")>
            <Icon path=icon />
            {label}
        </A>
    }
}

#[component]
pub fn Footer() -> impl IntoView {
    view! {
        <footer class="mx-auto w-full max-w-6xl px-4 pb-8 text-center text-sm sm:px-6 sm:text-left">
            <a href="https://github.com/mariinkys/cocookies">
                {concat!("Cocookies ", env!("CARGO_PKG_VERSION"))}
            </a>
        </footer>
    }
}
