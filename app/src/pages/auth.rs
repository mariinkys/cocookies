use leptos::{form::ActionForm, prelude::*};
use leptos_meta::Title;
use leptos_router::components::{A, Redirect};

use crate::{
    api::{Login, Register},
    components::{
        form::{Field, go_to},
        layout::use_session,
        toast::on_finish,
    },
    i18n::use_texts,
};

#[component]
pub fn LoginPage() -> impl IntoView {
    let t = use_texts();
    let session = use_session().get_untracked();
    let login = ServerAction::<Login>::new();
    on_finish(move || login.value().get(), |_| go_to("/"));

    view! {
        <Title text=t.login />
        {session.user.is_some().then(|| view! { <Redirect path="/" /> })}
        <section class="mx-auto max-w-md">
            <h1 class="page-title">{t.login}</h1>
            <p class="mt-2 mb-8 text-lg text-muted">{t.login_intro}</p>
            <ActionForm action=login attr:class="panel space-y-5">
                <Field label=t.email>
                    <input class="input" type="email" name="email" autocomplete="username" required />
                </Field>
                <Field label=t.password>
                    <input
                        class="input"
                        type="password"
                        name="password"
                        autocomplete="current-password"
                        required
                    />
                </Field>
                <button class="button button-primary w-full" disabled=login.pending()>
                    {t.login}
                </button>
            </ActionForm>
            <div class="mt-6 space-y-3 text-center">
                {session
                    .allow_registration
                    .then(|| {
                        view! {
                            <p>
                                {t.no_account} " " <A href="/register">{t.register}</A>
                            </p>
                        }
                    })}
                {session
                    .guest_access
                    .then(|| {
                        view! {
                            <p>
                                <A href="/shared">{t.browse_shared}</A>
                            </p>
                        }
                    })}
            </div>
        </section>
    }
}

#[component]
pub fn RegisterPage() -> impl IntoView {
    let t = use_texts();
    let register = ServerAction::<Register>::new();
    on_finish(move || register.value().get(), |_| go_to("/"));

    view! {
        <Title text=t.register />
        <section class="mx-auto max-w-md">
            <h1 class="page-title">{t.register}</h1>
            <p class="mt-2 mb-8 text-lg text-muted">{t.register_intro}</p>
            <ActionForm action=register attr:class="panel space-y-5">
                <Field label=t.name>
                    <input class="input" name="name" autocomplete="name" required />
                </Field>
                <Field label=t.email>
                    <input class="input" type="email" name="email" autocomplete="username" required />
                </Field>
                <Field label=t.password hint=t.password_hint>
                    <input
                        class="input"
                        type="password"
                        name="password"
                        autocomplete="new-password"
                        minlength="8"
                        required
                    />
                </Field>
                <Field label=t.repeat_password>
                    <input
                        class="input"
                        type="password"
                        name="confirmation"
                        autocomplete="new-password"
                        required
                    />
                </Field>
                <button class="button button-primary w-full" disabled=register.pending()>
                    {t.register}
                </button>
            </ActionForm>
            <p class="mt-6 text-center">{t.have_account} " " <A href="/login">{t.login}</A></p>
        </section>
    }
}
