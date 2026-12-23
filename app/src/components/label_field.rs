use leptos::{ev::MouseEvent, prelude::*, task::spawn_local};
use web_sys::{HtmlElement, wasm_bindgen::JsCast};

use crate::{
    api::{DeleteLabel, list_labels},
    components::{
        dialog::{Dialog, DialogRef, close, open},
        icon::{Icon, TRASH},
        toast::{on_finish, use_toaster},
    },
    i18n::use_texts,
    models::{Label, LabelKind},
};

/// A text field that also offers the values used before. The list is open while it has the focus.
#[component]
pub fn LabelField(kind: LabelKind, value: RwSignal<String>) -> impl IntoView {
    let t = use_texts();
    let (id, title) = match kind {
        LabelKind::Category => ("category", t.category),
        LabelKind::Difficulty => ("difficulty", t.difficulty),
    };

    let labels = RwSignal::new(Vec::<Label>::new());
    Effect::new(move || {
        spawn_local(async move {
            if let Ok(saved) = list_labels(kind).await {
                labels.try_set(saved);
            }
        });
    });
    let matches = move || {
        let typed = value.get().trim().to_lowercase();
        let labels = labels.get();
        let is_chosen = labels
            .iter()
            .any(|label| label.name.to_lowercase() == typed);
        labels
            .into_iter()
            .filter(|label| is_chosen || label.name.to_lowercase().contains(&typed))
            .collect::<Vec<_>>()
    };

    let choose = move |name: String| {
        value.set(name);
        let focused = document().active_element();
        if let Some(focused) = focused.and_then(|focused| focused.dyn_into::<HtmlElement>().ok()) {
            let _ = focused.blur();
        }
    };
    let dialog = DialogRef::new();
    let deleting = RwSignal::new(Label::default());
    let ask = move |label: Label| {
        deleting.set(label);
        open(dialog);
    };
    let keep_focus = |ev: MouseEvent| ev.prevent_default();

    view! {
        <div>
            <label for=id class="mb-1.5 block font-semibold">
                {title}
            </label>
            <div class="combobox" class:has-options=move || !labels.read().is_empty()>
                <input id=id class="input" autocomplete="off" bind:value=value />
                <ul class="options" aria-label=title on:mousedown=keep_focus>
                    {move || {
                        matches()
                            .into_iter()
                            .map(|label| {
                                view! { <Choice label choose ask /> }
                            })
                            .collect_view()
                    }}
                </ul>
            </div>
            <p class="mt-1 text-sm text-muted">
                {move || {
                    if labels.read().is_empty() { t.first_label_hint } else { t.label_hint }
                }}
            </p>
            <DeleteLabelDialog kind dialog deleting labels value />
        </div>
    }
}

#[component]
fn Choice(
    label: Label,
    choose: impl Fn(String) + 'static,
    ask: impl Fn(Label) + 'static,
) -> impl IntoView {
    let t = use_texts();
    let name = label.name.clone();
    let delete = format!("{} {name}", t.delete);
    view! {
        <li>
            <button type="button" class="option" on:click=move |_| choose(name.clone())>
                {label.name.clone()}
            </button>
            <button
                type="button"
                class="option-delete"
                aria-label=delete.clone()
                title=delete
                on:click=move |_| ask(label.clone())
            >
                <Icon path=TRASH />
            </button>
        </li>
    }
}

#[component]
fn DeleteLabelDialog(
    kind: LabelKind,
    dialog: DialogRef,
    deleting: RwSignal<Label>,
    labels: RwSignal<Vec<Label>>,
    value: RwSignal<String>,
) -> impl IntoView {
    let t = use_texts();
    let toaster = use_toaster();
    let delete = ServerAction::<DeleteLabel>::new();
    on_finish(
        move || delete.value().get(),
        move |_| {
            let name = deleting.get().name;
            labels.write().retain(|label| label.name != name);
            if value.get() == name {
                value.set(String::new());
            }
            close(dialog);
            toaster.success(t.label_deleted);
        },
    );
    let confirm = move |_| {
        let name = deleting.get().name;
        delete.dispatch(DeleteLabel { kind, name });
    };

    view! {
        <Dialog dialog title=Signal::derive(move || t.delete_label_question(&deleting.read().name))>
            <p class="mt-2 mb-6">{move || t.label_usage(deleting.read().recipes)}</p>
            <div class="flex flex-wrap justify-end gap-3">
                <button type="button" class="button button-plain" on:click=move |_| close(dialog)>
                    {t.cancel}
                </button>
                <button
                    type="button"
                    class="button button-danger"
                    disabled=delete.pending()
                    on:click=confirm
                >
                    {t.delete}
                </button>
            </div>
        </Dialog>
    }
}
