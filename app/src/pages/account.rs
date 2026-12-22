use leptos::{form::ActionForm, prelude::*};
use leptos_meta::Title;

use crate::{
    api::{ChangePassword, DeleteAccount, Logout, LogoutEverywhere, UpdateProfile},
    components::{
        dialog::{DeleteDialog, DeleteDialogButtons},
        form::{Field, go_to},
        layout::use_session,
        toast::{on_finish, use_toaster},
    },
    i18n::{Lang, use_texts},
    models::User,
    preferences::{THEMES, current_theme, set_lang, set_theme},
};

#[component]
pub fn AccountPage() -> impl IntoView {
    let t = use_texts();
    let user = use_session().get_untracked().user;
    let logout = ServerAction::<Logout>::new();
    on_finish(move || logout.value().get(), |_| go_to("/login"));

    view! {
        <Title text=t.account />
        <div class="mx-auto max-w-2xl space-y-8">
            <div class="flex flex-wrap items-center justify-between gap-4">
                <h1 class="page-title">{t.account}</h1>
                <ActionForm action=logout>
                    <button class="button button-plain">{t.logout}</button>
                </ActionForm>
            </div>
            {user.map(|user| view! { <ProfileForm user /> })}
            <Preferences />
            <PasswordForm />
            <Sessions />
            <DeleteAccountForm />
        </div>
    }
}

#[component]
fn ProfileForm(user: User) -> impl IntoView {
    let t = use_texts();
    let update = ServerAction::<UpdateProfile>::new();
    let toaster = use_toaster();
    let session = use_session();
    on_finish(
        move || update.value().get(),
        move |user| {
            session.write().user = Some(user);
            toaster.success(t.saved);
        },
    );

    view! {
        <ActionForm action=update attr:class="panel space-y-5">
            <h2 class="section-title">{t.profile}</h2>
            <Field label=t.name>
                <input class="input" name="name" value=user.name autocomplete="name" required />
            </Field>
            <Field label=t.email>
                <input
                    class="input"
                    type="email"
                    name="email"
                    value=user.email
                    autocomplete="username"
                    required
                />
            </Field>
            <button class="button button-primary" disabled=update.pending()>
                {t.save_changes}
            </button>
        </ActionForm>
    }
}

#[component]
fn Preferences() -> impl IntoView {
    let t = use_texts();
    let lang = expect_context::<Lang>();
    let themes = THEMES
        .into_iter()
        .zip([t.theme_system, t.theme_light, t.theme_dark])
        .map(|(theme, name)| {
            view! {
                <option value=theme selected=theme == current_theme()>
                    {name}
                </option>
            }
        });

    view! {
        <section class="panel">
            <h2 class="section-title">{t.preferences}</h2>
            <p class="mt-2 mb-5 text-muted">{t.preferences_hint}</p>
            <div class="grid gap-5 sm:grid-cols-2">
                <Field label=t.theme>
                    <select class="input" on:change=move |ev| set_theme(&event_target_value(&ev))>
                        {themes.collect_view()}
                    </select>
                </Field>
                <Field label=t.language>
                    <select class="input" on:change=move |ev| set_lang(&event_target_value(&ev))>
                        <option value="es" selected=lang == Lang::Es>
                            "Español"
                        </option>
                        <option value="en" selected=lang == Lang::En>
                            "English"
                        </option>
                    </select>
                </Field>
            </div>
        </section>
    }
}

#[component]
fn PasswordForm() -> impl IntoView {
    let t = use_texts();
    let change = ServerAction::<ChangePassword>::new();
    let toaster = use_toaster();
    on_finish(
        move || change.value().get(),
        move |_| toaster.success(t.password_changed),
    );

    view! {
        <ActionForm action=change attr:class="panel space-y-5">
            <h2 class="section-title">{t.change_password}</h2>
            <p class="text-muted">{t.change_password_hint}</p>
            <Field label=t.current_password>
                <input
                    class="input"
                    type="password"
                    name="current"
                    autocomplete="current-password"
                    required
                />
            </Field>
            <Field label=t.new_password hint=t.password_hint>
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
            <button class="button button-primary" disabled=change.pending()>
                {t.change_password}
            </button>
        </ActionForm>
    }
}

#[component]
fn Sessions() -> impl IntoView {
    let t = use_texts();
    let logout = ServerAction::<LogoutEverywhere>::new();
    on_finish(move || logout.value().get(), |_| go_to("/login"));

    view! {
        <section class="panel">
            <h2 class="section-title">{t.sessions}</h2>
            <p class="mt-2 mb-5 text-muted">{t.sessions_hint}</p>
            <ActionForm action=logout>
                <button class="button button-plain" disabled=logout.pending()>
                    {t.logout_everywhere}
                </button>
            </ActionForm>
        </section>
    }
}

#[component]
fn DeleteAccountForm() -> impl IntoView {
    let t = use_texts();
    let delete = ServerAction::<DeleteAccount>::new();
    on_finish(move || delete.value().get(), |_| go_to("/login"));

    view! {
        <section class="panel">
            <h2 class="section-title">{t.delete_account}</h2>
            <p class="mt-2 mb-5 text-muted">{t.delete_account_hint}</p>
            <DeleteDialog
                label=t.delete_account
                question=t.delete_account_question
                warning=t.delete_account_warning
            >
                <ActionForm action=delete attr:class="space-y-5">
                    <Field label=t.current_password>
                        <input
                            class="input"
                            type="password"
                            name="password"
                            autocomplete="current-password"
                            required
                        />
                    </Field>
                    <DeleteDialogButtons label=t.delete_account pending=delete.pending() />
                </ActionForm>
            </DeleteDialog>
        </section>
    }
}
