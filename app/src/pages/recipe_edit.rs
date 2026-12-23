use std::sync::atomic::{AtomicUsize, Ordering};

use leptos::{ev::SubmitEvent, html, prelude::*};
use leptos_meta::Title;
use leptos_router::{
    components::A,
    hooks::{use_navigate, use_params_map},
};
use web_sys::{File, FormData, HtmlFormElement, wasm_bindgen::JsCast};

use crate::{
    api::{get_recipe, import_recipe, save_recipe},
    components::{
        form::Field,
        label_field::LabelField,
        layout::use_session,
        photo::PhotoField,
        toast::{on_finish, use_toaster},
    },
    error::AppError,
    i18n::use_texts,
    models::{Ingredient, LabelKind, Nutrition, Recipe, Step, format_number, parse_number},
    pages::not_found::NotFound,
};

const MAX_PHOTO_BYTES: f64 = 20.0 * 1024.0 * 1024.0;

#[component]
pub fn NewRecipePage() -> impl IntoView {
    let t = use_texts();
    let draft = RwSignal::new(Recipe {
        servings: 4,
        ingredients: vec![Ingredient::default(); 3],
        steps: vec![Step::default()],
        ..Default::default()
    });
    view! {
        <Title text=t.new_recipe />
        <div class="mx-auto max-w-4xl">
            <h1 class="page-title mb-6">{t.new_recipe}</h1>
            <ImportPanel draft />
            {move || view! { <RecipeForm id=None recipe=draft.get() /> }}
        </div>
    }
}

#[component]
pub fn EditRecipePage() -> impl IntoView {
    let t = use_texts();
    let params = use_params_map();
    let recipe = Resource::new(
        move || params.read().get("id").unwrap_or_default(),
        get_recipe,
    );
    view! {
        <Title text=t.edit_recipe />
        <Suspense>
            {move || Suspend::new(async move {
                match recipe.await {
                    Ok(details) if details.is_owner => {
                        view! {
                            <div class="mx-auto max-w-4xl">
                                <h1 class="page-title mb-6">{t.edit_recipe}</h1>
                                <RecipeForm id=Some(details.id) recipe=details.recipe />
                            </div>
                        }
                            .into_any()
                    }
                    _ => view! { <NotFound /> }.into_any(),
                }
            })}
        </Suspense>
    }
}

#[component]
fn ImportPanel(draft: RwSignal<Recipe>) -> impl IntoView {
    let t = use_texts();
    let service = StoredValue::new(use_session().get_untracked().ai_service);
    let toaster = use_toaster();
    let url_input = NodeRef::<html::Input>::new();
    let unreadable_url = RwSignal::new(None::<String>);

    let import = Action::new_local(|form: &FormData| import_recipe(form.clone().into()));
    let import_with_ai = Action::new_local(|form: &FormData| import_recipe(form.clone().into()));
    let is_busy = move || import.pending().get() || import_with_ai.pending().get();
    Effect::new(move || match import.value().get() {
        Some(Ok(recipe)) => {
            draft.set(recipe);
            toaster.success(t.imported);
        }
        Some(Err(AppError::ImportNeedsAi)) if service.read_value().is_some() => {
            unreadable_url.set(url_input.get_untracked().map(|input| input.value()));
        }
        Some(Err(error)) => toaster.error(t.error(&error)),
        None => {}
    });
    on_finish(
        move || import_with_ai.value().get(),
        move |recipe| {
            draft.set(recipe);
            unreadable_url.set(None);
            toaster.success(t.imported_with_ai);
        },
    );
    let submit_to = move |action: Action<FormData, Result<Recipe, AppError>>| {
        move |ev: SubmitEvent| {
            ev.prevent_default();
            unreadable_url.set(None);
            if let Ok(form) = FormData::new_with_form(&event_target(&ev)) {
                action.dispatch_local(form);
            }
        }
    };
    let read_url_with_ai = move |_| {
        if let (Some(url), Ok(form)) = (unreadable_url.get(), FormData::new())
            && form.append_with_str("url_for_ai", &url).is_ok()
        {
            import_with_ai.dispatch_local(form);
        }
    };

    view! {
        <details class="panel panel-butter mb-8">
            <summary class="section-title cursor-pointer">{t.import_title}</summary>
            <div class="mt-5 grid gap-8 md:auto-cols-fr md:grid-flow-col">
                <form class="space-y-4" on:submit=submit_to(import)>
                    <h3 class="import-title">
                        {t.import_web} <span class="tag tag-plain">{t.without_ai}</span>
                    </h3>
                    <p>{t.import_web_hint}</p>
                    <Field label=t.import_url>
                        <input
                            class="input"
                            type="url"
                            name="url"
                            placeholder="https://"
                            required
                            node_ref=url_input
                        />
                    </Field>
                    <button class="button button-primary" disabled=is_busy>
                        {t.import_submit}
                    </button>
                </form>
                {service
                    .get_value()
                    .map(|service| {
                        view! {
                            <form class="space-y-4" on:submit=submit_to(import_with_ai)>
                                <h3 class="import-title">
                                    {t.import_ai} <span class="tag tag-butter">{t.with_ai}</span>
                                </h3>
                                <p>{t.import_ai_hint(&service)}</p>
                                <Field label=t.import_file>
                                    <input
                                        class="input"
                                        type="file"
                                        name="file"
                                        accept="image/jpeg,image/png,image/webp,application/pdf"
                                        required
                                    />
                                </Field>
                                <button class="button button-butter" disabled=is_busy>
                                    {t.import_ai_submit(&service)}
                                </button>
                            </form>
                        }
                    })}
            </div>
            <div role="status">
                {move || {
                    if import_with_ai.pending().get() {
                        return view! { <p class="mt-5 font-semibold">{t.import_ai_reading}</p> }
                            .into_any();
                    }
                    if import.pending().get() {
                        return view! { <p class="mt-5 font-semibold">{t.import_reading}</p> }
                            .into_any();
                    }
                    let service = service.get_value().filter(|_| unreadable_url.read().is_some());
                    service
                        .map(|service| {
                            view! {
                                <div class="mt-6 space-y-4 rounded-2xl border-2 border-butter p-5">
                                    <p>{t.import_web_needs_ai(&service)}</p>
                                    <button
                                        type="button"
                                        class="button button-butter"
                                        on:click=read_url_with_ai
                                    >
                                        {t.import_ai_submit(&service)}
                                    </button>
                                </div>
                            }
                        })
                        .into_any()
                }}
            </div>
        </details>
    }
}

#[derive(Clone, Copy)]
struct IngredientRow {
    key: usize,
    name: RwSignal<String>,
    quantity: RwSignal<String>,
    unit: RwSignal<String>,
    notes: RwSignal<String>,
}

#[derive(Clone, Copy)]
struct StepRow {
    key: usize,
    instructions: RwSignal<String>,
    duration: RwSignal<String>,
}

fn next_key() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn text_signal(text: Option<String>) -> RwSignal<String> {
    RwSignal::new(text.unwrap_or_default())
}

fn number_signal(number: Option<f64>) -> RwSignal<String> {
    text_signal(number.map(format_number))
}

fn minutes_signal(minutes: Option<u32>) -> RwSignal<String> {
    text_signal(minutes.map(|minutes| minutes.to_string()))
}

impl From<Ingredient> for IngredientRow {
    fn from(ingredient: Ingredient) -> Self {
        Self {
            key: next_key(),
            name: RwSignal::new(ingredient.name),
            quantity: number_signal(ingredient.quantity),
            unit: text_signal(ingredient.unit),
            notes: text_signal(ingredient.notes),
        }
    }
}

impl IngredientRow {
    fn read(self) -> Result<Ingredient, AppError> {
        Ok(Ingredient {
            name: self.name.get_untracked(),
            quantity: optional_number(self.quantity)?,
            unit: Some(self.unit.get_untracked()),
            notes: Some(self.notes.get_untracked()),
        })
    }
}

impl From<Step> for StepRow {
    fn from(step: Step) -> Self {
        Self {
            key: next_key(),
            instructions: RwSignal::new(step.instructions),
            duration: minutes_signal(step.duration),
        }
    }
}

impl StepRow {
    fn read(self) -> Result<Step, AppError> {
        Ok(Step {
            instructions: self.instructions.get_untracked(),
            duration: optional_minutes(self.duration)?,
        })
    }
}

fn optional_number(signal: RwSignal<String>) -> Result<Option<f64>, AppError> {
    let text = signal.get_untracked();
    if text.trim().is_empty() {
        return Ok(None);
    }
    parse_number(&text).map(Some).ok_or(AppError::InvalidNumber)
}

fn optional_minutes(signal: RwSignal<String>) -> Result<Option<u32>, AppError> {
    let text = signal.get_untracked();
    if text.trim().is_empty() {
        return Ok(None);
    }
    text.trim()
        .parse()
        .map(Some)
        .map_err(|_| AppError::InvalidNumber)
}

#[derive(Clone, Copy)]
struct NutritionFields {
    enabled: RwSignal<bool>,
    portion: RwSignal<String>,
    unit: RwSignal<String>,
    nutrients: [RwSignal<String>; 8],
}

impl From<Option<Nutrition>> for NutritionFields {
    fn from(nutrition: Option<Nutrition>) -> Self {
        let enabled = RwSignal::new(nutrition.is_some());
        let nutrition = nutrition.unwrap_or_default();
        Self {
            enabled,
            portion: number_signal(Some(nutrition.serving_size_value)),
            nutrients: nutrition.nutrients().map(number_signal),
            unit: RwSignal::new(nutrition.serving_size_unit),
        }
    }
}

impl NutritionFields {
    fn read(self) -> Result<Option<Nutrition>, AppError> {
        if !self.enabled.get_untracked() {
            return Ok(None);
        }
        let [
            calories,
            protein,
            carbs,
            sugar,
            fat,
            saturated_fat,
            fiber,
            sodium,
        ] = self.nutrients;
        Ok(Some(Nutrition {
            serving_size_value: optional_number(self.portion)?.ok_or(AppError::InvalidNumber)?,
            serving_size_unit: self.unit.get_untracked(),
            calories: optional_number(calories)?,
            protein_g: optional_number(protein)?,
            carbs_g: optional_number(carbs)?,
            sugar_g: optional_number(sugar)?,
            fat_g: optional_number(fat)?,
            saturated_fat_g: optional_number(saturated_fat)?,
            fiber_g: optional_number(fiber)?,
            sodium_mg: optional_number(sodium)?,
        }))
    }
}

#[derive(Clone, Copy)]
struct Fields {
    title: RwSignal<String>,
    description: RwSignal<String>,
    category: RwSignal<String>,
    difficulty: RwSignal<String>,
    prep_time: RwSignal<String>,
    cook_time: RwSignal<String>,
    servings: RwSignal<String>,
    image: RwSignal<Option<String>>,
    shared: RwSignal<bool>,
    ingredients: RwSignal<Vec<IngredientRow>>,
    steps: RwSignal<Vec<StepRow>>,
    nutrition: NutritionFields,
}

impl From<Recipe> for Fields {
    fn from(recipe: Recipe) -> Self {
        Self {
            title: RwSignal::new(recipe.title),
            description: text_signal(recipe.description),
            category: text_signal(recipe.category),
            difficulty: text_signal(recipe.difficulty),
            prep_time: minutes_signal(recipe.prep_time),
            cook_time: minutes_signal(recipe.cook_time),
            servings: RwSignal::new(recipe.servings.to_string()),
            image: RwSignal::new(recipe.image),
            shared: RwSignal::new(recipe.shared),
            ingredients: RwSignal::new(recipe.ingredients.into_iter().map(Into::into).collect()),
            steps: RwSignal::new(recipe.steps.into_iter().map(Into::into).collect()),
            nutrition: recipe.nutrition.into(),
        }
    }
}

impl Fields {
    fn read(self) -> Result<Recipe, AppError> {
        let ingredients = self.ingredients.get_untracked().into_iter();
        let steps = self.steps.get_untracked().into_iter();
        let mut recipe = Recipe {
            title: self.title.get_untracked(),
            description: Some(self.description.get_untracked()),
            category: Some(self.category.get_untracked()),
            difficulty: Some(self.difficulty.get_untracked()),
            prep_time: optional_minutes(self.prep_time)?,
            cook_time: optional_minutes(self.cook_time)?,
            servings: optional_minutes(self.servings)?.unwrap_or_default(),
            image: self.image.get_untracked(),
            shared: self.shared.get_untracked(),
            ingredients: ingredients
                .map(IngredientRow::read)
                .collect::<Result<_, _>>()?,
            steps: steps.map(StepRow::read).collect::<Result<_, _>>()?,
            nutrition: self.nutrition.read()?,
        };
        recipe.normalize();
        recipe.validate()?;
        Ok(recipe)
    }
}

fn form_data(
    form: &HtmlFormElement,
    id: Option<&str>,
    fields: Fields,
) -> Result<FormData, AppError> {
    let recipe = serde_json::to_string(&fields.read()?).map_err(|_| AppError::Internal)?;
    let form = FormData::new_with_form(form).map_err(|_| AppError::Internal)?;
    let photo: Option<File> = form.get("photo").dyn_into().ok();
    if photo.is_some_and(|photo| photo.size() > MAX_PHOTO_BYTES) {
        return Err(AppError::InvalidPhoto);
    }
    let _ = form.append_with_str("recipe", &recipe);
    if let Some(id) = id {
        let _ = form.append_with_str("id", id);
    }
    Ok(form)
}

#[component]
fn RecipeForm(id: Option<String>, recipe: Recipe) -> impl IntoView {
    let t = use_texts();
    let fields = Fields::from(recipe);
    let toaster = use_toaster();
    let back = id
        .as_ref()
        .map_or("/".to_owned(), |id| format!("/recipes/{id}"));

    let save = Action::new_local(|form: &FormData| save_recipe(form.clone().into()));
    let navigate = use_navigate();
    on_finish(
        move || save.value().get(),
        move |id| {
            toaster.success(t.recipe_saved);
            navigate(&format!("/recipes/{id}"), Default::default());
        },
    );
    let submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        match form_data(&event_target(&ev), id.as_deref(), fields) {
            Ok(form) => {
                save.dispatch_local(form);
            }
            Err(error) => toaster.error(t.error(&error)),
        }
    };

    view! {
        <form class="space-y-8" on:submit=submit novalidate>
            <BasicFields fields />
            <IngredientFields rows=fields.ingredients />
            <StepFields rows=fields.steps />
            <NutritionPanel fields=fields.nutrition />
            <label class="panel flex cursor-pointer items-start gap-3">
                <input type="checkbox" class="mt-1 size-5 accent-blue" bind:checked=fields.shared />
                <span>
                    <strong>{t.share_recipe}</strong>
                    <span class="block text-muted">{t.share_hint}</span>
                </span>
            </label>
            <div class="flex flex-wrap gap-3">
                <button class="button button-primary" disabled=save.pending()>
                    {t.save_recipe}
                </button>
                <A href=back attr:class="button button-plain">
                    {t.cancel}
                </A>
            </div>
        </form>
    }
}

#[component]
fn BasicFields(fields: Fields) -> impl IntoView {
    let t = use_texts();

    view! {
        <section class="panel grid gap-5 sm:grid-cols-6">
            <div class="sm:col-span-6">
                <PhotoField image=fields.image title=fields.title />
            </div>
            <div class="sm:col-span-6">
                <Field label=t.title>
                    <input class="input text-lg font-bold" bind:value=fields.title />
                </Field>
            </div>
            <div class="sm:col-span-6">
                <Field label=t.description>
                    <textarea class="input" rows="3" bind:value=fields.description />
                </Field>
            </div>
            <div class="sm:col-span-2">
                <Field label=t.prep_time hint=t.minutes>
                    <input class="input" inputmode="numeric" bind:value=fields.prep_time />
                </Field>
            </div>
            <div class="sm:col-span-2">
                <Field label=t.cook_time hint=t.minutes>
                    <input class="input" inputmode="numeric" bind:value=fields.cook_time />
                </Field>
            </div>
            <div class="sm:col-span-2">
                <Field label=t.servings>
                    <input class="input" inputmode="numeric" bind:value=fields.servings />
                </Field>
            </div>
            <div class="sm:col-span-3">
                <LabelField kind=LabelKind::Category value=fields.category />
            </div>
            <div class="sm:col-span-3">
                <LabelField kind=LabelKind::Difficulty value=fields.difficulty />
            </div>
        </section>
    }
}

#[component]
fn IngredientFields(rows: RwSignal<Vec<IngredientRow>>) -> impl IntoView {
    let t = use_texts();
    let add = move |_| rows.write().push(Ingredient::default().into());
    view! {
        <section class="panel">
            <h2 class="section-title mb-4">{t.ingredients}</h2>
            <ul class="space-y-4 sm:space-y-2">
                <For each=move || rows.get() key=|row| row.key let:row>
                    <li class="flex items-center gap-2">
                        <div class="grid flex-1 grid-cols-2 gap-2 sm:grid-cols-[5rem_8rem_1fr_1fr]">
                            <input
                                class="input"
                                inputmode="decimal"
                                placeholder=t.quantity
                                aria-label=t.quantity
                                bind:value=row.quantity
                            />
                            <input
                                class="input"
                                placeholder=t.unit
                                aria-label=t.unit
                                bind:value=row.unit
                            />
                            <input
                                class="input max-sm:col-span-2"
                                placeholder=t.ingredient
                                aria-label=t.ingredient
                                bind:value=row.name
                            />
                            <input
                                class="input max-sm:col-span-2"
                                placeholder=t.notes
                                aria-label=t.notes
                                bind:value=row.notes
                            />
                        </div>
                        <RowButtons rows is_row=move |other: &IngredientRow| other.key == row.key />
                    </li>
                </For>
            </ul>
            <button type="button" class="button button-plain mt-4" on:click=add>
                {t.add_ingredient}
            </button>
        </section>
    }
}

#[component]
fn StepFields(rows: RwSignal<Vec<StepRow>>) -> impl IntoView {
    let t = use_texts();
    let add = move |_| rows.write().push(Step::default().into());
    let number = move |key| {
        rows.read()
            .iter()
            .position(|row| row.key == key)
            .map(|i| i + 1)
    };
    view! {
        <section class="panel">
            <h2 class="section-title mb-4">{t.steps}</h2>
            <ol class="space-y-5">
                <For each=move || rows.get() key=|row| row.key let:row>
                    <li class="flex items-start gap-3">
                        <span class="w-7 pt-2 text-right font-display text-2xl text-blue">
                            {move || number(row.key)}
                        </span>
                        <div class="flex-1 space-y-2">
                            <textarea
                                class="input"
                                rows="2"
                                aria-label=t.step
                                bind:value=row.instructions
                            />
                            <label class="flex items-center gap-2 text-sm text-muted">
                                <input
                                    class="input w-20"
                                    inputmode="numeric"
                                    bind:value=row.duration
                                />
                                {t.minutes}
                            </label>
                        </div>
                        <RowButtons rows is_row=move |other: &StepRow| other.key == row.key />
                    </li>
                </For>
            </ol>
            <button type="button" class="button button-plain mt-4" on:click=add>
                {t.add_step}
            </button>
        </section>
    }
}

#[component]
fn RowButtons<T: Send + Sync + 'static>(
    rows: RwSignal<Vec<T>>,
    is_row: impl Fn(&T) -> bool + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let t = use_texts();
    let position = move || rows.read().iter().position(is_row).unwrap_or_default();
    let is_first = move || position() == 0;
    let is_last = move || position() + 1 >= rows.read().len();
    let move_up = move |_| {
        let index = untrack(position);
        rows.write().swap(index, index - 1);
    };
    let move_down = move |_| {
        let index = untrack(position);
        rows.write().swap(index, index + 1);
    };
    let remove = move |_| rows.write().retain(|row| !is_row(row));

    view! {
        <div class="flex flex-col gap-1 sm:flex-row">
            <button
                type="button"
                class="round-button"
                aria-label=t.move_up
                title=t.move_up
                disabled=is_first
                on:click=move_up
            >
                "↑"
            </button>
            <button
                type="button"
                class="round-button"
                aria-label=t.move_down
                title=t.move_down
                disabled=is_last
                on:click=move_down
            >
                "↓"
            </button>
            <button
                type="button"
                class="round-button"
                aria-label=t.remove
                title=t.remove
                on:click=remove
            >
                "×"
            </button>
        </div>
    }
}

#[component]
fn NutritionPanel(fields: NutritionFields) -> impl IntoView {
    let t = use_texts();
    let inputs = move || {
        t.nutrients
            .into_iter()
            .zip(fields.nutrients)
            .map(|(label, value)| {
                view! {
                    <Field label>
                        <input class="input" inputmode="decimal" bind:value=value />
                    </Field>
                }
            })
            .collect_view()
    };
    view! {
        <section class="panel">
            <label class="flex cursor-pointer items-center gap-3">
                <input type="checkbox" class="size-5 accent-blue" bind:checked=fields.enabled />
                <strong>{t.add_nutrition}</strong>
            </label>
            <Show when=move || fields.enabled.get()>
                <div class="mt-5 grid grid-cols-2 gap-4 sm:grid-cols-4">
                    <Field label=t.portion>
                        <input class="input" inputmode="decimal" bind:value=fields.portion />
                    </Field>
                    <Field label=t.unit>
                        <input class="input" bind:value=fields.unit />
                    </Field>
                </div>
                <div class="mt-4 grid grid-cols-2 items-end gap-4 sm:grid-cols-4">{inputs()}</div>
            </Show>
        </section>
    }
}
