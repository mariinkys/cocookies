use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::{
    components::{A, Form},
    hooks::use_query_map,
};
use web_sys::{HtmlFormElement, wasm_bindgen::JsCast};

use crate::{
    api::list_recipes,
    components::{
        cookie::Cookie,
        icon::{CLOCK, Icon, LEVEL, PEOPLE},
        layout::use_session,
    },
    i18n::use_texts,
    models::{RecipeCard, RecipePage, RecipeQuery, Scope, Sort},
    pages::not_found::NotFound,
};

#[component]
pub fn MyRecipesPage() -> impl IntoView {
    view! { <RecipeList scope=Scope::Mine /> }
}

#[component]
pub fn SharedRecipesPage() -> impl IntoView {
    view! { <RecipeList scope=Scope::Shared /> }
}

#[component]
fn RecipeList(scope: Scope) -> impl IntoView {
    let t = use_texts();
    let title = match scope {
        Scope::Mine => t.my_recipes,
        Scope::Shared => t.shared_recipes,
    };
    let params = use_query_map();
    let query = Memo::new(move |_| {
        let params = params.read();
        let param = |name: &str| params.get(name).unwrap_or_default();
        RecipeQuery {
            scope,
            search: param("search"),
            category: param("category"),
            sort: Sort::parse(&param("sort")),
            page: param("page").parse().unwrap_or(1).max(1),
        }
    });
    let page = Resource::new(move || query.get(), list_recipes);

    view! {
        <Title text=title />
        <h1 class="page-title mb-6">{title}</h1>
        <Transition>
            {move || Suspend::new(async move {
                match page.await {
                    Ok(page) => view! { <Results page query=query.get_untracked() /> }.into_any(),
                    Err(_) => view! { <NotFound /> }.into_any(),
                }
            })}
        </Transition>
    }
}

#[component]
fn Results(page: RecipePage, query: RecipeQuery) -> impl IntoView {
    let t = use_texts();
    let is_filtered = !query.search.is_empty() || !query.category.is_empty();
    if page.total == 0 && !is_filtered {
        return view! { <EmptyList scope=query.scope /> }.into_any();
    }

    let unit = if page.total == 1 {
        t.recipe_one
    } else {
        t.recipe_many
    };
    let count = format!("{} {unit}", page.total);
    view! {
        <Filters categories=page.categories query=query.clone() />
        <p class="mt-6 mb-4 text-muted" role="status">
            {if page.total == 0 { t.no_results.to_owned() } else { count }}
        </p>
        <ul class="grid grid-cols-2 gap-x-4 gap-y-8 sm:grid-cols-3 sm:gap-x-6 lg:grid-cols-4">
            {page
                .recipes
                .into_iter()
                .map(|recipe| view! { <Card recipe show_shared=query.scope == Scope::Mine /> })
                .collect_view()}
        </ul>
        <Pagination query pages=page.pages />
    }
    .into_any()
}

#[component]
fn EmptyList(scope: Scope) -> impl IntoView {
    let t = use_texts();
    let (title, hint) = match scope {
        Scope::Mine if use_session().read_untracked().ai_import => {
            (t.empty_mine, t.empty_mine_import_hint)
        }
        Scope::Mine => (t.empty_mine, t.empty_mine_hint),
        Scope::Shared => (t.empty_shared, t.empty_shared_hint),
    };
    view! {
        <section class="panel flex flex-col items-center gap-3 py-14 text-center">
            <h2 class="section-title">{title}</h2>
            <p class="max-w-prose text-muted">{hint}</p>
            {(scope == Scope::Mine)
                .then(|| {
                    view! {
                        <A href="/recipes/new" attr:class="button button-primary mt-3">
                            {t.new_recipe}
                        </A>
                    }
                })}
        </section>
    }
}

#[component]
fn Filters(categories: Vec<String>, query: RecipeQuery) -> impl IntoView {
    let t = use_texts();
    let is_filtered = !query.search.is_empty() || !query.category.is_empty();
    let sort_names = [
        t.sort_newest,
        t.sort_oldest,
        t.sort_title,
        t.sort_title_desc,
    ];
    let submit = |ev| {
        let form = event_target::<web_sys::HtmlSelectElement>(&ev).form();
        if let Some(form) = form.and_then(|form| form.dyn_into::<HtmlFormElement>().ok()) {
            let _ = form.request_submit();
        }
    };

    view! {
        <Form method="GET" action="" attr:class="flex flex-wrap gap-2 sm:gap-3">
            <input
                class="input min-w-56 flex-1"
                type="search"
                name="search"
                value=query.search
                placeholder=t.search_recipes
                aria-label=t.search_recipes
            />
            {(!categories.is_empty())
                .then(|| {
                    view! {
                        <select
                            class="input w-auto max-sm:grow"
                            name="category"
                            aria-label=t.category
                            on:change=submit
                        >
                            <option value="">{t.all_categories}</option>
                            {categories
                                .into_iter()
                                .map(|category| {
                                    let selected = category == query.category;
                                    view! {
                                        <option value=category.clone() selected=selected>
                                            {category.clone()}
                                        </option>
                                    }
                                })
                                .collect_view()}
                        </select>
                    }
                })}
            <select class="input w-auto max-sm:grow" name="sort" aria-label=t.sort on:change=submit>
                {Sort::ALL
                    .into_iter()
                    .zip(sort_names)
                    .map(|(sort, name)| {
                        view! {
                            <option value=sort.as_str() selected=sort == query.sort>
                                {name}
                            </option>
                        }
                    })
                    .collect_view()}
            </select>
            <button class="button button-primary max-sm:w-full">{t.search}</button>
            {is_filtered
                .then(|| {
                    view! {
                        <A href="?" attr:class="button button-plain">
                            {t.clear_filters}
                        </A>
                    }
                })}
        </Form>
    }
}

#[component]
fn Card(recipe: RecipeCard, show_shared: bool) -> impl IntoView {
    let t = use_texts();
    let time = (recipe.total_time > 0).then(|| format!("{} min", recipe.total_time));

    view! {
        <li>
            <A href=format!("/recipes/{}", recipe.id) attr:class="group block no-underline">
                <div class="picture relative aspect-square">
                    <Picture url=recipe.image_url title=recipe.title.clone() />
                    {recipe
                        .category
                        .map(|category| view! { <span class="tag card-category">{category}</span> })}
                    {(show_shared && recipe.shared)
                        .then(|| {
                            view! {
                                <span class="card-shared" title=t.shared_badge>
                                    <Icon path=PEOPLE />
                                    <span class="sr-only">{t.shared_badge}</span>
                                </span>
                            }
                        })}
                </div>
                <h2 class="mt-3 text-lg leading-snug font-bold text-ink group-hover:underline">
                    {recipe.title}
                </h2>
                <p class="card-details">
                    {time
                        .map(|time| {
                            view! {
                                <span title=t.total_time>
                                    <Icon path=CLOCK />
                                    {time}
                                </span>
                            }
                        })}
                    {recipe
                        .difficulty
                        .map(|difficulty| {
                            view! {
                                <span class="min-w-0" title=t.difficulty>
                                    <Icon path=LEVEL />
                                    <span class="truncate">{difficulty}</span>
                                </span>
                            }
                        })}
                </p>
            </A>
        </li>
    }
}

#[component]
pub fn Picture(url: Option<String>, title: String) -> impl IntoView {
    match url {
        Some(url) => view! {
            <img src=url alt="" class="size-full object-cover" referrerpolicy="no-referrer" />
        }
        .into_any(),
        None => view! { <Cookie title /> }.into_any(),
    }
}

#[component]
fn Pagination(query: RecipeQuery, pages: u32) -> impl IntoView {
    let t = use_texts();
    if pages < 2 {
        return ().into_any();
    }

    let current = query.page.min(pages);
    let link = |page: u32| {
        let mut params = leptos_router::params::ParamsMap::new();
        params.insert("search", query.search.clone());
        params.insert("category", query.category.clone());
        params.insert("sort", query.sort.as_str().to_owned());
        params.insert("page", page.to_string());
        params.to_query_string()
    };
    let previous = (current > 1).then(|| link(current - 1));
    let next = (current < pages).then(|| link(current + 1));

    view! {
        <nav class="mt-10 flex items-center justify-center gap-4" aria-label=t.pages>
            {previous
                .map(|href| {
                    view! {
                        <A href attr:class="button button-plain">
                            {t.previous}
                        </A>
                    }
                })}
            <span>{format!("{current} / {pages}")}</span>
            {next
                .map(|href| {
                    view! {
                        <A href attr:class="button button-plain">
                            {t.next}
                        </A>
                    }
                })}
        </nav>
    }
    .into_any()
}
