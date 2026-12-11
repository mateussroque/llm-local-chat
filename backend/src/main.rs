mod config;
mod domain;
mod error;
mod handlers;
mod providers;
mod repositories;
mod services;

use axum::{
    http::{header, HeaderValue, Method},
    routing::get,
    Router,
};
use handlers::AppState;
use providers::OllamaProvider;
use services::ChatService;
use sqlx::postgres::PgPoolOptions;
use std::{sync::Arc, time::Duration};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let config = config::Config::from_env().map_err(std::io::Error::other)?;
    let db = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    tracing::info!("database connected and migrations applied");
    let provider = Arc::new(
        OllamaProvider::new(config.ollama_base_url, config.ollama_model)
            .map_err(std::io::Error::other)?,
    );
    let state = AppState {
        chat: Arc::new(ChatService { db, provider }),
    };
    let frontend_origin = HeaderValue::from_str(&config.frontend_url)?;
    let cors = CorsLayer::new()
        .allow_origin(frontend_origin)
        .allow_methods([Method::GET, Method::POST, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE]);
    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/api/runtime/status", get(handlers::runtime_status))
        .route(
            "/api/conversations",
            get(handlers::list_conversations).post(handlers::create_conversation),
        )
        .route(
            "/api/conversations/{id}",
            get(handlers::get_conversation).delete(handlers::delete_conversation),
        )
        .route(
            "/api/conversations/{id}/messages",
            axum::routing::post(handlers::send_message),
        )
        .route("/api/metrics/summary", get(handlers::metrics))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", config.backend_port)).await?;
    tracing::info!(port = config.backend_port, "API listening");
    axum::serve(listener, app).await?;
    Ok(())
}
