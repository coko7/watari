mod config;
mod csp;
mod csrf;
mod db;
mod error;
mod oidc;
mod ratelimit;
mod routes;
mod rustypaste;
mod session;
mod state;
mod templates;
mod token_map;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::routing::get;
use axum_csrf::CsrfConfig;
use axum_extra::extract::cookie::Key;
use sha2::{Digest, Sha512};
use tower_http::services::ServeDir;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::state::AppState;

/// Never follows redirects: rustypaste short links redirect to user-chosen
/// URLs, so following them in `/decrypt/fetch` would be an SSRF hole.
fn http_client(timeout_secs: u64) -> reqwest::Result<reqwest::Client> {
    let timeout = std::time::Duration::from_secs(timeout_secs);
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(timeout)
        .read_timeout(timeout)
        .build()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = config::AppConfig::from_env()?;
    tracing::info!(?config, "starting watari");

    let db = db::connect(&config.database_path).await?;

    info!("loading token map");
    let token_map = token_map::TokenMap::load(&config.token_bindings_path)
        .map_err(|e| anyhow::anyhow!("failed to load token bindings: {e}"))?;

    let http = http_client(config.rustypaste_timeout_secs)?;

    info!("creating new Rustypaste client");
    let rustypaste =
        rustypaste::RustypasteClient::new(http.clone(), config.rustypaste_internal_url.clone());

    info!("performing OIDC discovery");
    let oidc = oidc::OidcContext::discover(
        &http,
        &config.oidc_issuer_url,
        &config.oidc_client_id,
        &config.oidc_client_secret,
        &config.oidc_redirect_uri,
    )
    .await?;

    // cookie 0.18's `Key::from` needs exactly/at-least 64 bytes; our SESSION_SECRET
    // is only required to be 32+ bytes (watari.md §5), so expand it deterministically.
    let cookie_key = Key::from(&Sha512::digest(&config.session_secret));
    let csrf_config = CsrfConfig::default().with_key(Some(cookie_key.clone()));

    info!("creating AppState");
    let state = AppState {
        config: Arc::new(config),
        db,
        http,
        token_map: Arc::new(token_map),
        rustypaste,
        oidc: Arc::new(oidc),
        cookie_key,
        csrf_config,
    };

    let auth_routes = Router::new()
        .route("/auth/callback", get(oidc::callback))
        .layer(ratelimit::governor_layer());

    let max_body_bytes = state.config.rustypaste_max_body_bytes as usize;

    info!("setting up axum router");
    let app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/auth/login", get(oidc::login))
        .route("/auth/logout", axum::routing::post(oidc::logout))
        .merge(auth_routes)
        .merge(routes::router(max_body_bytes))
        .merge(routes::public_router())
        .nest_service("/static", ServeDir::new("static"))
        .layer(axum::middleware::from_fn(csp::csp_middleware))
        .with_state(state.clone());

    let addr = format!("0.0.0.0:{}", state.config.app_port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!(%addr, "listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    Ok(())
}

/// As PID 1 in the container, a signal without a handler is ignored, so
/// `docker stop` would wait and then kill running uploads.
async fn shutdown_signal() {
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("installing a SIGTERM handler never fails on a running tokio runtime");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn http_client_does_not_follow_redirects() {
        let app = Router::new()
            .route(
                "/short",
                get(|| async { axum::response::Redirect::to("/secret") }),
            )
            .route("/secret", get(|| async { "secret" }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/short", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });

        let resp = http_client(5).unwrap().get(url).send().await.unwrap();
        assert!(resp.status().is_redirection());
    }
}
