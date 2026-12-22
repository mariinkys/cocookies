use leptos::{ev::MouseEvent, prelude::*};
use web_sys::{HtmlElement, wasm_bindgen::JsCast};

use crate::i18n::use_texts;

/// A text field that also offers the values used before. The list is open while it has the focus.
#[component]
pub fn Combobox(
    id: &'static str,
    label: &'static str,
    value: RwSignal<String>,
    #[prop(into)] options: Signal<Vec<String>>,
) -> impl IntoView {
    let t = use_texts();
    let matches = move || {
        let typed = value.get().trim().to_lowercase();
        let options = options.get();
        let is_chosen = options.iter().any(|option| option.to_lowercase() == typed);
        options
            .into_iter()
            .filter(|option| is_chosen || option.to_lowercase().contains(&typed))
            .collect::<Vec<_>>()
    };
    let choose = move |option: String| {
        value.set(option);
        let focused = document().active_element();
        if let Some(focused) = focused.and_then(|focused| focused.dyn_into::<HtmlElement>().ok()) {
            let _ = focused.blur();
        }
    };
    let keep_focus = |ev: MouseEvent| ev.prevent_default();

    view! {
        <div>
            <label for=id class="mb-1.5 block font-semibold">
                {label}
            </label>
            <div class="combobox" class:has-options=move || !options.read().is_empty()>
                <input id=id class="input" autocomplete="off" bind:value=value />
                <ul class="options" aria-label=label on:mousedown=keep_focus>
                    {move || {
                        matches()
                            .into_iter()
                            .map(|option| {
                                let text = option.clone();
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            on:click=move |_| choose(option.clone())
                                        >
                                            {text}
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()
                    }}
                </ul>
            </div>
            <p class="mt-1 text-sm text-muted">
                {move || {
                    if options.read().is_empty() { t.first_label_hint } else { t.label_hint }
                }}
            </p>
        </div>
    }
}
