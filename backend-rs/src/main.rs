mod auth;
mod config;
mod error;
mod extraction;
mod models;
mod ocr;
mod routes;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderValue, Method},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tokio::sync::Semaphore;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    services::ServeDir,
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::AppConfig;
use crate::error::AppError;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<AppConfig>,
    pub http_client: reqwest::Client,
    pub ocr_semaphore: Arc<Semaphore>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            "info,po_extraction_backend=debug,tower_http=info".into()
        }))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Arc::new(AppConfig::from_env());

    tokio::fs::create_dir_all(&config.storage_dir)
        .await
        .expect("Gagal membuat direktori storage");

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await
        .expect("Gagal terhubung ke PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .expect("Gagal menjalankan migrasi database");

    let http_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(config.llm_timeout_seconds))
        .build()
        .expect("Gagal membuat HTTP client");

    let origins: Vec<HeaderValue> = config
        .cors_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(tower_http::cors::Any);

    let state = AppState {
        db,
        config: config.clone(),
        http_client,
        ocr_semaphore: Arc::new(Semaphore::new(4)),
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .merge(routes::api_router())
        .nest_service("/storage", ServeDir::new(&config.storage_dir))
        // Batas upload 16 MB (sedikit di atas batas validasi 15 MB)
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!("Backend Rust berjalan di http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Gagal bind TCP listener");
    axum::serve(listener, app)
        .await
        .expect("Server Axum berhenti dengan error");
}

async fn health_check(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await?;

    Ok(Json(json!({
        "status": "ok",
        "service": "po-extraction-backend-rs"
    })))
}
