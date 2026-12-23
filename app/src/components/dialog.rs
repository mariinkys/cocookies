use leptos::{context::Provider, html, prelude::*};

use crate::{
    components::{
        icon::{Icon, TRASH},
        toast::Toasts,
    },
    i18n::use_texts,
};

pub type DialogRef = NodeRef<html::Dialog>;

pub fn open(dialog: DialogRef) {
    if let Some(dialog) = dialog.get() {
        let _ = dialog.show_modal();
    }
}

pub fn close(dialog: DialogRef) {
    if let Some(dialog) = dialog.get() {
        dialog.close();
    }
}

#[component]
pub fn Dialog(
    dialog: DialogRef,
    #[prop(into)] title: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <dialog node_ref=dialog class="dialog" aria-label=title>
            <h2 class="section-title">{title}</h2>
            {children()}
            // The page behind an open dialog is out of reach, its toasts included.
            <Toasts />
        </dialog>
    }
}

/// The form that deletes goes inside and ends with [`DeleteDialogButtons`].
#[component]
pub fn DeleteDialog(
    label: &'static str,
    question: &'static str,
    warning: &'static str,
    #[prop(optional)] compact: bool,
    children: Children,
) -> impl IntoView {
    let dialog = DialogRef::new();
    view! {
        <button
            type="button"
            class="button button-delete"
            class:compact=compact
            aria-label=label
            title=label
            on:click=move |_| open(dialog)
        >
            <Icon path=TRASH />
            <span>{label}</span>
        </button>
        <Dialog dialog title=question.to_owned()>
            <p class="mt-2 mb-6">{warning}</p>
            <Provider value=dialog>{children()}</Provider>
        </Dialog>
    }
}

#[component]
pub fn DeleteDialogButtons(
    label: &'static str,
    #[prop(into)] pending: Signal<bool>,
) -> impl IntoView {
    let t = use_texts();
    let dialog = expect_context::<DialogRef>();
    view! {
        <div class="flex flex-wrap justify-end gap-3">
            <button type="button" class="button button-plain" on:click=move |_| close(dialog)>
                {t.cancel}
            </button>
            <button class="button button-danger" disabled=pending>
                {label}
            </button>
        </div>
    }
}
