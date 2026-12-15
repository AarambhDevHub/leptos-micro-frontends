//! Aarambh Console gateway.
//!
//! One public origin for the whole system. It owns authentication, publishes the
//! app registry and reverse-proxies every request to the right micro-frontend.

pub mod auth;
pub mod config;
pub mod error;
pub mod proxy;
pub mod registry;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::Request,
    http::{HeaderName, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use hyper_util::{client::legacy::Client, client::legacy::connect::HttpConnector, rt::TokioExecutor};
use tower_http::{
    compression::CompressionLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use console_types::{CSRF_HEADER, CSRF_VALUE};

use crate::{auth::StoredUser, config::Config, error::ApiError, registry::Registry};

pub type HttpClient = Client<HttpConnector, Body>;

pub struct AppState {
    pub config: Config,
    pub users: Vec<StoredUser>,
    /// Verified against when the email is unknown (constant-time-ish logins).
    pub dummy_hash: String,
    pub client: HttpClient,
    pub registry: Registry,
}

impl AppState {
    pub fn new(config: Config) -> Result<Arc<Self>, String> {
        let users = auth::seed_users(&config.demo_password)?;
        let dummy_hash = auth::hash_password("not-a-real-password")?;
        let client =
            Client::builder(TokioExecutor::new()).pool_idle_timeout(Duration::from_secs(30)).build_http();
        Ok(Arc::new(Self { config, users, dummy_hash, client, registry: Registry::new() }))
    }
}

/// Rejects state-changing `/api` calls that lack our custom header.
async fn csrf_guard(req: Request, next: Next) -> Response {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    let has_header = req.headers().get(CSRF_HEADER).and_then(|v| v.to_str().ok()) == Some(CSRF_VALUE);
    if safe || has_header {
        next.run(req).await
    } else {
        ApiError::forbidden("Missing CSRF header").into_response()
    }
}

async fn api_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Unknown API route")
}

pub fn build_app(state: Arc<AppState>) -> Router {
    let api = Router::new()
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/me", get(auth::me))
        .route("/apps", get(registry::list_apps))
        .route("/{*rest}", any(api_not_found))
        .layer(middleware::from_fn(csrf_guard));

    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .nest("/api", api)
        .fallback(proxy::gateway_fallback)
        .with_state(state)
        // Baseline hardening for everything served from the console origin.
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("same-origin"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("SAMEORIGIN"),
        ))
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(StatusCode::GATEWAY_TIMEOUT, Duration::from_secs(30)))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}
