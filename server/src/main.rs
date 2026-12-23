use std::net::SocketAddr;

use app::{
    backend::{AppState, auth, config::Config, images},
    error::AppError,
};
use leptos::prelude::get_configuration;
use tokio::{net::TcpListener, signal};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => serve().await,
        ["reset-password", email] => reset_password(email).await,
        _ => anyhow::bail!("usage: server [reset-password <email>]"),
    }
}

async fn reset_password(email: &str) -> anyhow::Result<()> {
    let state = AppState::new(Config::from_env()?).await?;
    match auth::reset_password(&state, email).await {
        Ok(password) => {
            println!("New password for {email}: {password}");
            Ok(())
        }
        Err(AppError::NotFound) => anyhow::bail!("there is no account with the email {email}"),
        Err(error) => Err(error.into()),
    }
}

async fn serve() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let options = get_configuration(None)?.leptos_options;
    let address = options.site_addr;
    let state = AppState::new(Config::from_env()?).await?;
    tokio::spawn(images::import_links(state.clone()));
    let router = server::router(state, options);

    let listener = TcpListener::bind(address).await?;
    tracing::info!("listening on http://{address}");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

async fn shutdown_signal() {
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())
        .expect("signal handlers can be installed");
    tokio::select! {
        _ = signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}
