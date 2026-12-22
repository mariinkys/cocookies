use std::net::SocketAddr;

use app::backend::{AppState, config::Config, images};
use leptos::prelude::get_configuration;
use tokio::{net::TcpListener, signal};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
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
