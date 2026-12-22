use leptos::{html, prelude::*};
use web_sys::Url;

use crate::{components::cookie::Cookie, i18n::use_texts};

pub fn image_path(name: &str) -> String {
    format!("/images/{name}")
}

#[component]
pub fn Picture(image: Option<String>, title: String) -> impl IntoView {
    match image {
        Some(name) => {
            view! { <img src=image_path(&name) alt="" class="size-full object-cover" loading="lazy" /> }
                .into_any()
        }
        None => view! { <Cookie title /> }.into_any(),
    }
}

/// The chosen file travels with the form as `photo`.
#[component]
pub fn PhotoField(image: RwSignal<Option<String>>, title: RwSignal<String>) -> impl IntoView {
    let t = use_texts();
    let input = NodeRef::<html::Input>::new();
    let preview = RwSignal::new(image.get_untracked().as_deref().map(image_path));
    let choose = move |_| {
        let file = input
            .get()
            .and_then(|input| input.files())
            .and_then(|files| files.get(0));
        if let Some(url) = file.and_then(|file| Url::create_object_url_with_blob(&file).ok()) {
            preview.set(Some(url));
        }
    };
    let remove = move |_| {
        if let Some(input) = input.get() {
            input.set_value("");
        }
        preview.set(None);
        image.set(None);
    };

    view! {
        <div class="flex items-center gap-5">
            <div class="picture size-28 shrink-0 sm:size-36">
                {move || match preview.get() {
                    Some(url) => {
                        view! { <img src=url alt="" class="size-full object-cover" /> }.into_any()
                    }
                    None => view! { <Cookie title=title.get() /> }.into_any(),
                }}
            </div>
            <div>
                <p class="font-semibold">{t.photo}</p>
                <p class="mt-1 mb-3 text-sm text-muted">{t.photo_hint}</p>
                <div class="flex flex-wrap gap-2">
                    <label class="button button-plain photo-button max-sm:px-3">
                        {move || {
                            if preview.read().is_some() { t.change_photo } else { t.choose_photo }
                        }}
                        <input
                            node_ref=input
                            class="sr-only"
                            type="file"
                            name="photo"
                            accept="image/jpeg,image/png,image/webp"
                            on:change=choose
                        />
                    </label>
                    <Show when=move || preview.read().is_some()>
                        <button type="button" class="button button-plain max-sm:px-3" on:click=remove>
                            {t.remove_photo}
                        </button>
                    </Show>
                </div>
            </div>
        </div>
    }
}
