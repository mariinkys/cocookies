use leptos::prelude::*;

#[component]
pub fn Field(
    label: &'static str,
    #[prop(optional)] hint: &'static str,
    children: Children,
) -> impl IntoView {
    view! {
        <label class="block">
            <span class="mb-1.5 block font-semibold">{label}</span>
            {children()}
            {(!hint.is_empty())
                .then(|| view! { <span class="mt-1 block text-sm text-muted">{hint}</span> })}
        </label>
    }
}

/// Loads the page from scratch, so everything reflects the new session.
pub fn go_to(path: &str) {
    let _ = window().location().set_href(path);
}
