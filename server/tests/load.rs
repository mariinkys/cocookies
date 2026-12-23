//! Leptos shares some state between all the pages of a process, so this test needs its own.

use std::time::Duration;

use app::{
    backend::{AppState, auth, config::Config, recipes},
    models::{Ingredient, Recipe, Step},
};
use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, Request, header},
};
use leptos::prelude::LeptosOptions;
use tokio::{task::JoinSet, time::timeout};
use tower::ServiceExt;

#[tokio::test(flavor = "multi_thread")]
async fn pages_render_under_load() {
    let folder = std::env::temp_dir().join(format!("cocookies-{}", uuid::Uuid::new_v4()));
    let config = Config {
        database: folder.join("test.db"),
        images: folder.join("images"),
        cookie_secure: false,
        ..Config::from_env().unwrap()
    };
    let state = AppState::new(config).await.unwrap();
    let token = auth::register(&state, "Ana", "ana@example.com", "password1".into());
    let cookie = format!("session={}", token.await.unwrap());
    let headers = HeaderMap::from_iter([(header::COOKIE, cookie.parse().unwrap())]);
    let ana = auth::reader_id(&state, &headers).await.unwrap().unwrap();
    let recipe = Recipe {
        title: "Flan".into(),
        servings: 4,
        ingredients: vec![Ingredient {
            name: "Huevos".into(),
            ..Default::default()
        }],
        steps: vec![Step {
            instructions: "Batir".into(),
            duration: None,
        }],
        ..Default::default()
    };
    let id = recipes::save(&state, &ana, None, recipe, None)
        .await
        .unwrap();

    let options = LeptosOptions::builder().output_name("cocookies").build();
    let router = server::router(state, options);
    let mut pages = JoinSet::new();
    for path in [
        "/",
        "/account",
        "/recipes/new",
        &format!("/recipes/{id}/edit"),
    ]
    .repeat(50)
    {
        let request = Request::get(path).header(header::COOKIE, &cookie);
        let request = request.body(Body::empty()).unwrap();
        let page = router.clone().oneshot(request);
        let path = path.to_owned();
        pages.spawn(async move {
            let page = timeout(Duration::from_secs(30), async {
                let body = page.await.unwrap().into_body();
                to_bytes(body, usize::MAX).await.unwrap()
            });
            let page = page
                .await
                .unwrap_or_else(|_| panic!("{path} never finished"));
            assert!(String::from_utf8_lossy(&page).contains("</html>"), "{path}");
        });
    }
    pages.join_all().await;
    std::fs::remove_dir_all(folder).unwrap();
}
