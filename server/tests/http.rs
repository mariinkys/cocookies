use std::{path::PathBuf, time::Duration};

use app::{
    api::{
        ChangePassword, DeleteAccount, DeleteRecipe, ImportRecipe, ListRecipes, Login, Logout,
        Register, SaveRecipe,
    },
    backend::{AppState, config::Config},
};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, Response, StatusCode, header},
};
use leptos::{prelude::LeptosOptions, server_fn::ServerFn};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Server {
    router: Router,
    folder: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Server {
    async fn start(configure: impl FnOnce(&mut Config)) -> Self {
        let folder = std::env::temp_dir().join(format!("cocookies-{}", uuid::Uuid::new_v4()));
        let mut config = Config {
            database: folder.join("test.db"),
            cookie_secure: false,
            trust_proxy: true,
            guest_access: true,
            allow_registration: true,
            login_attempts_per_minute: 1000,
            ollama_url: Some("http://127.0.0.1:9".into()),
            ollama_model: "test".into(),
        };
        configure(&mut config);
        let state = AppState::new(config).await.unwrap();
        let options = LeptosOptions::builder().output_name("cocookies").build();
        Self {
            router: server::router(state, options),
            folder,
        }
    }

    async fn send(&self, request: Request<Body>) -> Response<Body> {
        self.router.clone().oneshot(request).await.unwrap()
    }

    async fn get(&self, path: &str, cookie: &str) -> Response<Body> {
        let request = Request::get(path)
            .header(header::COOKIE, cookie)
            .header(header::ACCEPT_LANGUAGE, "es-ES");
        self.send(request.body(Body::empty()).unwrap()).await
    }

    async fn form(&self, path: &str, fields: &str, cookie: &str) -> Response<Body> {
        let request = Request::post(path)
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header("x-forwarded-for", "1.1.1.1, 10.0.0.1");
        self.send(request.body(fields.to_owned().into()).unwrap())
            .await
    }

    async fn json(&self, path: &str, body: Value, cookie: &str) -> (StatusCode, Value) {
        let request = Request::post(path)
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json");
        let response = self
            .send(request.body(body.to_string().into()).unwrap())
            .await;
        let status = response.status();
        (
            status,
            serde_json::from_str(&text(response).await).unwrap_or_default(),
        )
    }

    async fn register(&self, name: &str) -> String {
        let fields = format!(
            "name={name}&email={name}@example.com&password=password1&confirmation=password1"
        );
        let response = self.form(Register::PATH, &fields, "").await;
        assert_eq!(response.status(), StatusCode::OK);
        session_cookie(&response)
    }

    async fn create(&self, title: &str, shared: bool, cookie: &str) -> String {
        let body = json!({ "id": null, "recipe": recipe(title, shared) });
        let (status, id) = self.json(SaveRecipe::PATH, body, cookie).await;
        assert_eq!(status, StatusCode::OK, "{id}");
        id.as_str().unwrap().to_owned()
    }

    async fn login(&self, password: &str) -> Response<Body> {
        let fields = format!("email=ana@example.com&password={password}");
        self.form(Login::PATH, &fields, "").await
    }
}

fn session_cookie(response: &Response<Body>) -> String {
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax"));
    cookie.split(';').next().unwrap().to_owned()
}

fn recipe(title: &str, shared: bool) -> Value {
    json!({
        "title": title,
        "category": "Postres",
        "servings": 4,
        "shared": shared,
        "ingredients": [{ "name": "Huevos", "quantity": 3 }],
        "steps": [{ "instructions": "Batir los huevos" }],
        "nutrition": { "calories": 120 },
    })
}

async fn text(response: Response<Body>) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn list(scope: &str, search: &str) -> Value {
    json!({ "query": {
        "scope": scope, "search": search, "category": "", "sort": "Newest", "page": 1
    }})
}

#[tokio::test]
async fn sessions_start_and_end() {
    let server = Server::start(|_| {}).await;
    let response = server.get("/", "").await;
    assert_eq!(response.headers()[header::LOCATION], "/login");

    let cookie = server.register("ana").await;
    assert_eq!(server.get("/", &cookie).await.status(), StatusCode::OK);

    server.form(Logout::PATH, "", &cookie).await;
    let response = server.get("/", &cookie).await;
    assert_eq!(response.headers()[header::LOCATION], "/login");
}

#[tokio::test]
async fn private_recipes_are_only_visible_to_their_owner() {
    let server = Server::start(|_| {}).await;
    let ana = server.register("ana").await;
    let bob = server.register("bob").await;
    let private = server.create("Flan secreto", false, &ana).await;
    let shared = server.create("Flan de todos", true, &ana).await;

    for (id, cookie, expected) in [
        (&private, ana.as_str(), StatusCode::OK),
        (&private, &bob, StatusCode::NOT_FOUND),
        (&private, "", StatusCode::NOT_FOUND),
        (&shared, &bob, StatusCode::OK),
        (&shared, "", StatusCode::OK),
    ] {
        let page = server.get(&format!("/recipes/{id}"), cookie).await;
        assert_eq!(page.status(), expected);
        let pdf = server.get(&format!("/recipes/{id}/pdf"), cookie).await;
        assert_eq!(pdf.status(), expected);
    }

    let (_, page) = server.json(ListRecipes::PATH, list("Shared", ""), "").await;
    assert_eq!(page["total"], 1);
    let (_, page) = server.json(ListRecipes::PATH, list("Mine", ""), "").await;
    assert_eq!(page["total"], 0);
    let (_, page) = server
        .json(ListRecipes::PATH, list("Mine", "SECRETO"), &ana)
        .await;
    assert_eq!(page["total"], 1);
    assert_eq!(page["categories"], json!(["Postres"]));
    let (_, page) = server
        .json(ListRecipes::PATH, list("Mine", "%"), &ana)
        .await;
    assert_eq!(page["total"], 0);
}

#[tokio::test]
async fn only_owners_change_recipes() {
    let server = Server::start(|_| {}).await;
    let ana = server.register("ana").await;
    let bob = server.register("bob").await;
    let id = server.create("Flan", true, &ana).await;
    let update = json!({ "id": id, "recipe": recipe("Flan de coco", true) });

    let (_, error) = server.json(SaveRecipe::PATH, update.clone(), &bob).await;
    assert_eq!(error, "NotFound");
    let (_, error) = server.json(SaveRecipe::PATH, update.clone(), "").await;
    assert_eq!(error, "Unauthorized");
    let response = server
        .form(DeleteRecipe::PATH, &format!("id={id}"), &bob)
        .await;
    assert_eq!(text(response).await, "\"NotFound\"");

    let (status, _) = server.json(SaveRecipe::PATH, update, &ana).await;
    assert_eq!(status, StatusCode::OK);
    let page = text(server.get(&format!("/recipes/{id}"), &bob).await).await;
    assert!(page.contains("Flan de coco"));

    server
        .form(DeleteRecipe::PATH, &format!("id={id}"), &ana)
        .await;
    let page = server.get(&format!("/recipes/{id}"), &ana).await;
    assert_eq!(page.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn invalid_recipes_are_rejected() {
    let server = Server::start(|_| {}).await;
    let ana = server.register("ana").await;
    let mut recipe = recipe("Flan", false);
    recipe["image_url"] = "javascript:alert(1)".into();
    let (_, error) = server
        .json(
            SaveRecipe::PATH,
            json!({ "id": null, "recipe": recipe }),
            &ana,
        )
        .await;
    assert_eq!(error, "InvalidImageUrl");
}

#[tokio::test]
async fn guests_and_registration_can_be_turned_off() {
    let server = Server::start(|config| {
        config.guest_access = false;
        config.allow_registration = false;
    })
    .await;
    let (_, error) = server.json(ListRecipes::PATH, list("Shared", ""), "").await;
    assert_eq!(error, "Unauthorized");
    let fields = "name=ana&email=ana@example.com&password=password1&confirmation=password1";
    let response = server.form(Register::PATH, fields, "").await;
    assert_eq!(text(response).await, "\"RegistrationClosed\"");
}

#[tokio::test]
async fn the_ai_import_is_off_without_ollama() {
    let server = Server::start(|_| {}).await;
    let ana = server.register("ana").await;
    let page = text(server.get("/recipes/new", &ana).await).await;
    assert!(page.contains("Importar con IA"));

    let server = Server::start(|config| config.ollama_url = None).await;
    let ana = server.register("ana").await;
    let page = text(server.get("/recipes/new", &ana).await).await;
    assert!(page.contains("Guardar receta") && !page.contains("Importar con IA"));

    let request = Request::post(ImportRecipe::PATH)
        .header(header::COOKIE, &ana)
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=x")
        .body(Body::from("--x--\r\n"));
    let response = server.send(request.unwrap()).await;
    assert_eq!(text(response).await, "\"ImportDisabled\"");
}

#[tokio::test]
async fn accounts_lock_after_repeated_failures() {
    let server = Server::start(|_| {}).await;
    server.register("ana").await;
    assert_eq!(server.login("password1").await.status(), StatusCode::OK);
    for _ in 0..5 {
        assert_ne!(server.login("wrong").await.status(), StatusCode::OK);
    }
    let response = server.login("password1").await;
    assert_eq!(text(response).await, "\"InvalidCredentials\"");
}

#[tokio::test]
async fn login_attempts_are_limited_per_client() {
    let server = Server::start(|config| config.login_attempts_per_minute = 1).await;
    server.login("wrong").await;
    let response = server.login("wrong").await;
    assert_eq!(text(response).await, "\"TooManyAttempts\"");
}

#[tokio::test]
async fn changing_the_password_closes_other_sessions() {
    let server = Server::start(|_| {}).await;
    let old = server.register("ana").await;
    let wrong = "current=nope&password=password2&confirmation=password2";
    let response = server.form(ChangePassword::PATH, wrong, &old).await;
    assert_eq!(text(response).await, "\"WrongPassword\"");

    let right = "current=password1&password=password2&confirmation=password2";
    let new = session_cookie(&server.form(ChangePassword::PATH, right, &old).await);
    let home = server.get("/", &old).await;
    assert_eq!(home.headers()[header::LOCATION], "/login");
    assert_eq!(server.get("/", &new).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn deleting_the_account_needs_the_password() {
    let server = Server::start(|_| {}).await;
    let ana = server.register("ana").await;
    let id = server.create("Flan", true, &ana).await;
    let response = server
        .form(DeleteAccount::PATH, "password=nope", &ana)
        .await;
    assert_eq!(text(response).await, "\"WrongPassword\"");

    server
        .form(DeleteAccount::PATH, "password=password1", &ana)
        .await;
    let page = server.get(&format!("/recipes/{id}"), "").await;
    assert_eq!(page.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn responses_are_hardened() {
    let server = Server::start(|_| {}).await;
    let response = server.get("/login", "").await;
    let headers = response.headers().clone();
    let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(policy.contains("script-src 'nonce-") && !policy.contains("unsafe-inline"));
    assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
    let page = text(response).await;
    assert!(page.contains("lang=\"es\"") && page.contains("Iniciar sesión"));

    let cross_site = Request::post(Login::PATH)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("email=a@b.c&password=x"));
    let response = server.send(cross_site.unwrap()).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    let huge = "x".repeat(2 * 1024 * 1024);
    let response = server.form(Login::PATH, &huge, "").await;
    assert_ne!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn secure_cookies_are_bound_to_the_host() {
    let server = Server::start(|config| config.cookie_secure = true).await;
    let cookie = server.register("ana").await;
    assert!(cookie.starts_with("__Host-session="));
    let response = server.get("/", &cookie).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .contains_key(header::STRICT_TRANSPORT_SECURITY)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pages_render_under_load() {
    let server = Server::start(|_| {}).await;
    let ana = server.register("ana").await;
    let id = server.create("Flan", false, &ana).await;
    let mut pages = tokio::task::JoinSet::new();
    for path in [
        "/",
        "/account",
        "/recipes/new",
        &format!("/recipes/{id}/edit"),
    ]
    .repeat(50)
    {
        let request = Request::get(path).header(header::COOKIE, &ana);
        let request = request.body(Body::empty()).unwrap();
        let router = server.router.clone();
        pages.spawn(async move { text(router.oneshot(request).await.unwrap()).await });
    }
    let render = async {
        while pages
            .join_next()
            .await
            .is_some_and(|page| page.unwrap().contains("</html>"))
        {}
    };
    tokio::time::timeout(Duration::from_secs(30), render)
        .await
        .expect("a page never finished");
    assert!(pages.is_empty());
}

#[tokio::test]
async fn text_from_users_is_escaped() {
    let server = Server::start(|_| {}).await;
    let ana = server.register("ana").await;
    let id = server.create("</title><img src=x>", true, &ana).await;
    let page = text(server.get(&format!("/recipes/{id}"), "").await).await;
    assert!(page.contains("&lt;/title>") && !page.contains("<img src=x>"));
}

#[tokio::test]
async fn the_health_check_and_old_links_work() {
    let server = Server::start(|_| {}).await;
    assert_eq!(server.get("/health", "").await.status(), StatusCode::OK);
    let response = server.get("/recipes/1/view", "").await;
    assert_eq!(response.headers()[header::LOCATION], "/recipes/1");
}
