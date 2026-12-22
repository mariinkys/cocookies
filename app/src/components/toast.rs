use std::time::Duration;

use leptos::{leptos_dom::helpers::TimeoutHandle, prelude::*};

use crate::{
    components::icon::{ALERT, CHECK, CLOSE, Icon},
    error::AppError,
    i18n::use_texts,
};

const VISIBLE_TIME: Duration = Duration::from_secs(6);

#[derive(Clone, Copy)]
struct Toast {
    text: &'static str,
    is_error: bool,
}

#[derive(Clone, Copy)]
pub struct Toaster {
    toast: RwSignal<Option<Toast>>,
    timer: StoredValue<Option<TimeoutHandle>>,
}

impl Toaster {
    pub fn new() -> Self {
        Self {
            toast: RwSignal::new(None),
            timer: StoredValue::new(None),
        }
    }

    pub fn success(self, text: &'static str) {
        self.show(text, false);
    }

    pub fn error(self, text: &'static str) {
        self.show(text, true);
    }

    fn show(self, text: &'static str, is_error: bool) {
        if let Some(timer) = self.timer.get_value() {
            timer.clear();
        }
        self.toast.set(Some(Toast { text, is_error }));
        let hide = set_timeout_with_handle(move || self.toast.set(None), VISIBLE_TIME);
        self.timer.set_value(hide.ok());
    }
}

pub fn use_toaster() -> Toaster {
    expect_context()
}

/// Each time an action ends, runs `on_success` or shows its error.
pub fn on_finish<T: 'static>(
    result: impl Fn() -> Option<Result<T, AppError>> + 'static,
    on_success: impl Fn(T) + 'static,
) {
    let t = use_texts();
    let toaster = use_toaster();
    Effect::new(move || match result() {
        Some(Ok(value)) => untrack(|| on_success(value)),
        Some(Err(error)) => toaster.error(t.error(&error)),
        None => {}
    });
}

#[component]
pub fn Toasts() -> impl IntoView {
    let t = use_texts();
    let Toaster { toast, .. } = use_toaster();
    view! {
        <div class="toasts" role="alert">
            {move || {
                toast
                    .get()
                    .map(|Toast { text, is_error }| {
                        view! {
                            <div class="toast" class:toast-error=is_error>
                                <Icon path=if is_error { ALERT } else { CHECK } />
                                <p class="flex-1">{text}</p>
                                <button
                                    type="button"
                                    class="cursor-pointer"
                                    aria-label=t.close
                                    on:click=move |_| toast.set(None)
                                >
                                    <Icon path=CLOSE />
                                </button>
                            </div>
                        }
                    })
            }}
        </div>
    }
}
