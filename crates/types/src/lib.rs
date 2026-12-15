//! Types shared by the gateway and every micro-frontend.
//!
//! This crate has **no** framework dependencies (no Leptos, no Axum) so it
//! compiles for both native and `wasm32` targets.

use serde::{Deserialize, Serialize};

/// Name of the HTTP-only cookie that carries the session JWT.
pub const SESSION_COOKIE: &str = "console_session";

/// Header every state-changing `/api` call must send (simple CSRF defence on
/// top of `SameSite=Lax`). Browsers will not add custom headers to cross-site
/// form posts, so a missing header means the request did not come from our JS.
pub const CSRF_HEADER: &str = "x-requested-with";
pub const CSRF_VALUE: &str = "aarambh-console";

/// Roles are ordered: `Viewer < Manager < Admin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Role {
    Viewer,
    Manager,
    Admin,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Viewer, Role::Manager, Role::Admin];

    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Viewer => "Viewer",
            Role::Manager => "Manager",
            Role::Admin => "Admin",
        }
    }

    pub fn parse(value: &str) -> Option<Role> {
        match value {
            "Viewer" => Some(Role::Viewer),
            "Manager" => Some(Role::Manager),
            "Admin" => Some(Role::Admin),
            _ => None,
        }
    }
}

/// The signed-in user, as returned by `GET /api/me`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: u32,
    pub name: String,
    pub email: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

/// JSON error body used by every `/api` endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiMessage {
    pub message: String,
}

fn default_true() -> bool {
    true
}

/// Each micro-frontend ships a `manifest.json` that looks like this. The
/// gateway aggregates them at `GET /api/apps` so the shell can build its
/// navigation without being redeployed when an app is added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppManifest {
    /// URL-safe identifier, also the path segment: `/apps/<name>/`.
    pub name: String,
    pub label: String,
    /// A short emoji or glyph shown in the navigation.
    pub icon: String,
    pub description: String,
    pub base_path: String,
    pub version: String,
    /// Lowest role allowed to open the app. Enforced by the gateway.
    pub min_role: Role,
    /// Sort key for the navigation.
    pub order: u32,
    /// Filled in by the gateway: `false` when the app is currently unreachable.
    #[serde(default = "default_true")]
    pub available: bool,
}
