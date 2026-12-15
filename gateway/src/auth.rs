//! Cookie + JWT authentication.
//!
//! The gateway is the only component that knows about passwords or signing keys.
//! Micro-frontends never see the token (it is `HttpOnly`); they just call
//! `GET /api/me`.

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{StatusCode, request::Parts},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use console_types::{LoginRequest, Role, SESSION_COOKIE, User};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};

use crate::{AppState, error::ApiError};

/// A seeded user with an Argon2 password hash.
#[derive(Debug, Clone)]
pub struct StoredUser {
    pub user: User,
    pub password_hash: String,
}

/// JWT payload. Kept small: everything an app needs to know about the caller.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Registered `sub` claim: must be a string per RFC 7519.
    pub sub: String,
    pub uid: u32,
    pub name: String,
    pub email: String,
    pub role: Role,
    pub iat: u64,
    pub exp: u64,
}

impl From<Claims> for User {
    fn from(c: Claims) -> Self {
        User { id: c.uid, name: c.name, email: c.email, role: c.role }
    }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn hash_password(password: &str) -> Result<String, String> {
    Argon2::default().hash_password(password.as_bytes()).map(|h| h.to_string()).map_err(|e| e.to_string())
}

fn verify_password(password: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}

/// Three demo accounts, one per role.
pub fn seed_users(demo_password: &str) -> Result<Vec<StoredUser>, String> {
    let hash = hash_password(demo_password)?;
    let make = |id, name: &str, email: &str, role| StoredUser {
        user: User { id, name: name.into(), email: email.into(), role },
        password_hash: hash.clone(),
    };
    Ok(vec![
        make(1, "Asha Admin", "admin@aarambh.dev", Role::Admin),
        make(2, "Mihir Manager", "manager@aarambh.dev", Role::Manager),
        make(3, "Veda Viewer", "viewer@aarambh.dev", Role::Viewer),
    ])
}

pub fn sign_token(state: &AppState, user: &User) -> Result<String, ApiError> {
    let iat = now_secs();
    let claims = Claims {
        sub: user.id.to_string(),
        uid: user.id,
        name: user.name.clone(),
        email: user.email.clone(),
        role: user.role,
        iat,
        exp: iat + state.config.token_ttl.as_secs(),
    };
    let key = EncodingKey::from_secret(state.config.jwt_secret.as_bytes())
        .map_err(|e| ApiError::internal(format!("bad signing key: {e}")))?;
    encode(&Header::new(Algorithm::HS256), &claims, &key)
        .map_err(|e| ApiError::internal(format!("could not sign token: {e}")))
}

pub fn verify_token(state: &AppState, token: &str) -> Option<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_required_spec_claims(&["exp", "sub"]);
    let key = DecodingKey::from_secret(state.config.jwt_secret.as_bytes()).ok()?;
    decode::<Claims>(token, &key, &validation).ok().map(|data| data.claims)
}

/// The authenticated caller, extracted from the session cookie.
#[derive(Debug, Clone)]
pub struct AuthUser(pub User);

impl FromRequestParts<Arc<AppState>> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Arc<AppState>) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);
        user_from_jar(state, &jar).map(AuthUser).ok_or_else(ApiError::unauthorized)
    }
}

pub fn user_from_jar(state: &AppState, jar: &CookieJar) -> Option<User> {
    let token = jar.get(SESSION_COOKIE)?.value().to_string();
    verify_token(state, &token).map(User::from)
}

fn session_cookie(state: &AppState, token: String) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(state.config.cookie_secure)
        .path("/")
        .max_age(time::Duration::seconds(state.config.token_ttl.as_secs() as i64))
        .build()
}

/// `POST /api/login`
pub async fn login(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Json(body): Json<LoginRequest>,
) -> Result<(CookieJar, Json<User>), ApiError> {
    let email = body.email.trim().to_lowercase();
    let found = state.users.iter().find(|u| u.user.email == email).cloned();

    // Always run one Argon2 verification, even for unknown emails, so response
    // time does not reveal which accounts exist.
    let hash = found.as_ref().map(|u| u.password_hash.clone()).unwrap_or_else(|| state.dummy_hash.clone());
    let password = body.password;
    let ok = tokio::task::spawn_blocking(move || verify_password(&password, &hash))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    match (found, ok) {
        (Some(stored), true) => {
            let token = sign_token(&state, &stored.user)?;
            tracing::info!(user = %stored.user.email, "login ok");
            Ok((jar.add(session_cookie(&state, token)), Json(stored.user)))
        }
        _ => {
            tracing::warn!(%email, "login failed");
            Err(ApiError::new(StatusCode::UNAUTHORIZED, "Invalid email or password"))
        }
    }
}

/// `POST /api/logout`
pub async fn logout(State(state): State<Arc<AppState>>, jar: CookieJar) -> (CookieJar, StatusCode) {
    // Always emit an expiring cookie (`jar.remove` stays silent when the request had none).
    let mut expired = session_cookie(&state, String::new());
    expired.set_max_age(time::Duration::ZERO);
    (jar.add(expired), StatusCode::NO_CONTENT)
}

/// `GET /api/me`
pub async fn me(AuthUser(user): AuthUser) -> Json<User> {
    Json(user)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_then_verify_round_trips() {
        let hash = hash_password("hunter2").unwrap();
        assert!(hash.starts_with("$argon2id$"), "{hash}");
        assert!(verify_password("hunter2", &hash));
        assert!(!verify_password("hunter3", &hash));
    }
}
