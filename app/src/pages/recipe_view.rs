use leptos::{form::ActionForm, prelude::*};
use leptos_meta::Title;
use leptos_router::{
    components::A,
    hooks::{use_navigate, use_params_map},
};

use crate::{
    api::{DeleteRecipe, get_recipe},
    components::{
        dialog::{DeleteDialog, DeleteDialogButtons},
        photo::Picture,
        toast::{on_finish, use_toaster},
    },
    i18n::use_texts,
    models::{Ingredient, Nutrition, RecipeDetails, Step, format_number},
    pages::not_found::NotFound,
};

#[component]
pub fn RecipePage() -> impl IntoView {
    let params = use_params_map();
    let recipe = Resource::new(
        move || params.read().get("id").unwrap_or_default(),
        get_recipe,
    );
    view! {
        <Suspense>
            {move || Suspend::new(async move {
                match recipe.await {
                    Ok(details) => view! { <Details details /> }.into_any(),
                    Err(_) => view! { <NotFound /> }.into_any(),
                }
            })}
        </Suspense>
    }
}

#[component]
fn Details(details: RecipeDetails) -> impl IntoView {
    let t = use_texts();
    let RecipeDetails {
        id,
        is_owner,
        updated_at,
        recipe,
    } = details;
    let base_servings = recipe.servings.max(1);
    let servings = RwSignal::new(base_servings);
    let scale = Signal::derive(move || f64::from(servings.get()) / f64::from(base_servings));
    let labels = [recipe.category, recipe.difficulty];

    view! {
        <Title text=recipe.title.clone() />
        <article>
            <header class="grid items-center gap-8 md:grid-cols-[2fr_3fr] lg:gap-12">
                <div class="picture aspect-square">
                    <Picture image=recipe.image title=recipe.title.clone() />
                </div>
                <div class="space-y-5">
                    <h1 class="page-title">{recipe.title}</h1>
                    <p class="flex flex-wrap gap-2">
                        {labels
                            .into_iter()
                            .flatten()
                            .map(|label| view! { <span class="tag">{label}</span> })
                            .collect_view()}
                        {(is_owner && recipe.shared)
                            .then(|| view! { <span class="tag tag-butter">{t.shared_badge}</span> })}
                    </p>
                    {recipe
                        .description
                        .map(|text| {
                            view! { <p class="max-w-prose text-lg whitespace-pre-line">{text}</p> }
                        })}
                    <Times prep=recipe.prep_time cook=recipe.cook_time />
                    <div class="flex flex-wrap gap-2 sm:gap-3">
                        <a
                            href=format!("/recipes/{id}/pdf")
                            rel="external"
                            download
                            class="button button-primary max-sm:grow max-sm:px-3"
                        >
                            {t.download_pdf}
                        </a>
                        {is_owner
                            .then(|| {
                                view! {
                                    <A
                                        href=format!("/recipes/{id}/edit")
                                        attr:class="button button-plain max-sm:grow max-sm:px-3"
                                    >
                                        {t.edit_recipe}
                                    </A>
                                    <DeleteButton id />
                                }
                            })}
                    </div>
                </div>
            </header>

            <div class="mt-12 grid gap-10 md:grid-cols-[2fr_3fr] lg:gap-12">
                <section class="panel self-start">
                    <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
                        <h2 class="section-title">{t.ingredients}</h2>
                        <ServingsPicker servings />
                    </div>
                    <Ingredients ingredients=recipe.ingredients scale />
                </section>
                <section>
                    <h2 class="section-title mb-5">{t.steps}</h2>
                    <Steps steps=recipe.steps />
                </section>
            </div>

            {recipe
                .nutrition
                .map(|nutrition| view! { <NutritionTable nutrition servings=base_servings /> })}

            <p class="mt-12 text-sm text-muted">{t.updated} " " {format_date(&updated_at)}</p>
        </article>
    }
}

fn format_date(iso: &str) -> String {
    let date = iso.get(..10).unwrap_or(iso);
    date.rsplit('-').collect::<Vec<_>>().join("/")
}

#[component]
fn Times(prep: Option<u32>, cook: Option<u32>) -> impl IntoView {
    let t = use_texts();
    let total = prep.zip(cook).map(|(prep, cook)| prep + cook);
    let times = [
        (t.prep_time, prep),
        (t.cook_time, cook),
        (t.total_time, total),
    ];
    view! {
        <dl class="flex flex-wrap gap-x-8 gap-y-3">
            {times
                .into_iter()
                .filter_map(|(label, minutes)| Some((label, minutes?)))
                .map(|(label, minutes)| {
                    view! {
                        <div>
                            <dt class="text-sm text-muted">{label}</dt>
                            <dd class="text-xl font-bold">{format!("{minutes} min")}</dd>
                        </div>
                    }
                })
                .collect_view()}
        </dl>
    }
}

#[component]
fn ServingsPicker(servings: RwSignal<u32>) -> impl IntoView {
    let t = use_texts();
    view! {
        <div class="flex items-center gap-2" role="group" aria-label=t.servings>
            <button
                type="button"
                class="round-button"
                aria-label=t.fewer_servings
                disabled=move || servings.get() == 1
                on:click=move |_| servings.update(|n| *n -= 1)
            >
                "−"
            </button>
            <span aria-live="polite">
                <strong>{servings}</strong>
                " "
                {t.servings.to_lowercase()}
            </span>
            <button
                type="button"
                class="round-button"
                aria-label=t.more_servings
                disabled=move || { servings.get() >= 1000 }
                on:click=move |_| servings.update(|n| *n += 1)
            >
                "+"
            </button>
        </div>
    }
}

#[component]
fn Ingredients(ingredients: Vec<Ingredient>, scale: Signal<f64>) -> impl IntoView {
    let rows = ingredients.into_iter().map(|ingredient| {
        let quantity = ingredient.quantity;
        let amount = move || quantity.map(|quantity| format_number(quantity * scale.get()));
        view! {
            <li>
                <label class="ingredient">
                    <input type="checkbox" class="mt-1 size-4 shrink-0 accent-blue" />
                    <span>
                        <strong>{amount} " " {ingredient.unit}</strong>
                        " "
                        {ingredient.name}
                        {ingredient
                            .notes
                            .map(|notes| view! { <span class="text-muted">", " {notes}</span> })}
                    </span>
                </label>
            </li>
        }
    });
    view! { <ul class="divide-y divide-line">{rows.collect_view()}</ul> }
}

#[component]
fn Steps(steps: Vec<Step>) -> impl IntoView {
    let steps = steps.into_iter().zip(1..).map(|(step, number)| {
        view! {
            <li class="flex gap-5">
                <span class="w-8 shrink-0 text-right font-display text-3xl leading-none text-blue">
                    {number}
                </span>
                <div class="max-w-prose">
                    <p class="text-lg leading-relaxed whitespace-pre-line">{step.instructions}</p>
                    {step
                        .duration
                        .map(|minutes| {
                            view! { <p class="mt-1 font-semibold text-muted">{format!("{minutes} min")}</p> }
                        })}
                </div>
            </li>
        }
    });
    view! { <ol class="space-y-7">{steps.collect_view()}</ol> }
}

#[component]
fn NutritionTable(nutrition: Nutrition, servings: u32) -> impl IntoView {
    let t = use_texts();
    let portion = format!(
        "{} {} {}",
        t.per,
        format_number(nutrition.serving_size_value),
        nutrition.serving_size_unit
    );
    let rows = t
        .nutrients
        .into_iter()
        .zip(nutrition.nutrients())
        .filter_map(|(label, value)| Some((label, value?)))
        .map(|(label, value)| {
            view! {
                <tr>
                    <th scope="row" class="py-2 text-left font-normal">
                        {label}
                    </th>
                    <td class="py-2 text-right font-bold">{format_number(value)}</td>
                    <td class="py-2 text-right">{format_number(value * f64::from(servings))}</td>
                </tr>
            }
        });

    view! {
        <section class="mt-12 max-w-xl">
            <h2 class="section-title mb-3">{t.nutrition}</h2>
            <table class="w-full tabular-nums">
                <thead class="border-b-2 border-ink text-sm">
                    <tr>
                        <td></td>
                        <th scope="col" class="pb-2 text-right">
                            {portion}
                        </th>
                        <th scope="col" class="pb-2 pl-4 text-right">
                            {format!("{} ({servings})", t.whole_recipe)}
                        </th>
                    </tr>
                </thead>
                <tbody class="divide-y divide-line">{rows.collect_view()}</tbody>
            </table>
        </section>
    }
}

#[component]
fn DeleteButton(id: String) -> impl IntoView {
    let t = use_texts();
    let delete = ServerAction::<DeleteRecipe>::new();
    let toaster = use_toaster();
    let navigate = use_navigate();
    on_finish(
        move || delete.value().get(),
        move |_| {
            toaster.success(t.recipe_deleted);
            navigate("/", Default::default());
        },
    );
    view! {
        <DeleteDialog
            label=t.delete_recipe
            question=t.delete_recipe_question
            warning=t.delete_recipe_warning
            compact=true
        >
            <ActionForm action=delete attr:class="space-y-5">
                <input type="hidden" name="id" value=id />
                <DeleteDialogButtons label=t.delete_recipe pending=delete.pending() />
            </ActionForm>
        </DeleteDialog>
    }
}
