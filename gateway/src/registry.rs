//! App registry: aggregates every micro-frontend's `manifest.json`.
//!
//! Adding an app means adding one `name=url` entry to `APPS`. The shell's
//! navigation is generated from this registry, so the shell is never redeployed.

use std::{collections::HashMap, time::Instant};

use axum::{Json, extract::State};
use console_types::AppManifest;
use futures_util::future::join_all;
use http_body_util::BodyExt;
use std::sync::Arc;
use tokio::{sync::RwLock, time::timeout};

use crate::{AppState, auth::AuthUser, config::Upstream, error::ApiError};

#[derive(Debug, Clone)]
struct Cached {
    manifest: AppManifest,
    fetched_at: Instant,
    /// `false` when the most recent refresh failed (we keep serving the stale copy).
    available: bool,
}

#[derive(Debug, Default)]
pub struct Registry {
    entries: RwLock<HashMap<String, Cached>>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the manifest for one app, refreshing it if it is stale.
    pub async fn get(&self, state: &AppState, upstream: &Upstream) -> Option<AppManifest> {
        self.refresh(state, upstream).await;
        let entries = self.entries.read().await;
        entries.get(&upstream.name).map(|c| {
            let mut manifest = c.manifest.clone();
            manifest.available = c.available;
            manifest
        })
    }

    async fn refresh(&self, state: &AppState, upstream: &Upstream) {
        {
            let entries = self.entries.read().await;
            if let Some(cached) = entries.get(&upstream.name) {
                if cached.available && cached.fetched_at.elapsed() < state.config.manifest_ttl {
                    return;
                }
                // Recently failed: do not hammer a down app on every request.
                if !cached.available && cached.fetched_at.elapsed() < state.config.manifest_ttl / 3 {
                    return;
                }
            }
        }

        let result = fetch_manifest(state, upstream).await;
        let mut entries = self.entries.write().await;
        match result {
            Ok(manifest) => {
                entries.insert(
                    upstream.name.clone(),
                    Cached { manifest, fetched_at: Instant::now(), available: true },
                );
            }
            Err(err) => {
                tracing::warn!(app = %upstream.name, %err, "manifest fetch failed");
                if let Some(cached) = entries.get_mut(&upstream.name) {
                    cached.available = false;
                    cached.fetched_at = Instant::now();
                }
            }
        }
    }
}

async fn fetch_manifest(state: &AppState, upstream: &Upstream) -> Result<AppManifest, String> {
    let uri = format!(
        "{}://{}/apps/{}/manifest.json",
        upstream.base.scheme_str().unwrap_or("http"),
        upstream.base.authority().map(|a| a.as_str()).unwrap_or_default(),
        upstream.name
    );
    let request =
        axum::http::Request::get(&uri).body(axum::body::Body::empty()).map_err(|e| e.to_string())?;

    let response = timeout(std::time::Duration::from_secs(2), state.client.request(request))
        .await
        .map_err(|_| "timed out".to_string())?
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!("status {}", response.status()));
    }
    let bytes = response.into_body().collect().await.map_err(|e| e.to_string())?.to_bytes();
    let mut manifest: AppManifest = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    // The manifest cannot lie about who it is: the gateway decides name and base path.
    manifest.name = upstream.name.clone();
    manifest.base_path = format!("/apps/{}/", upstream.name);
    manifest.available = true;
    Ok(manifest)
}

/// `GET /api/apps` – the apps the current user may open, sorted for the nav.
pub async fn list_apps(
    State(state): State<Arc<AppState>>,
    AuthUser(user): AuthUser,
) -> Result<Json<Vec<AppManifest>>, ApiError> {
    let lookups = state.config.apps.iter().map(|up| state.registry.get(&state, up));
    let mut apps: Vec<AppManifest> = join_all(lookups)
        .await
        .into_iter()
        .flatten()
        .filter(|manifest| user.role >= manifest.min_role)
        .collect();
    apps.sort_by_key(|m| (m.order, m.name.clone()));
    Ok(Json(apps))
}
