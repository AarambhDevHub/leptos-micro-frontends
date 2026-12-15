//! Fetch helpers for the gateway's `/api`.
//!
//! * same-origin, so the `HttpOnly` session cookie travels automatically
//! * every call carries the CSRF header the gateway insists on
//! * a `401` anywhere means "session gone": tell the other tabs and go to login

use console_types::{ApiMessage, CSRF_HEADER, CSRF_VALUE};
use gloo_net::http::{Request, Response};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    events::{self, ConsoleEvent},
    nav,
};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ApiError {
    #[error("You are not signed in")]
    Unauthorized,
    #[error("{message}")]
    Server { status: u16, message: String },
    #[error("Network error: {0}")]
    Network(String),
    #[error("Unexpected response: {0}")]
    Decode(String),
}

fn network(err: gloo_net::Error) -> ApiError {
    ApiError::Network(err.to_string())
}

/// Turns a response into `Ok(response)` or the right [`ApiError`].
async fn check(response: Response, redirect_on_401: bool) -> Result<Response, ApiError> {
    if response.ok() {
        return Ok(response);
    }
    if response.status() == 401 {
        if redirect_on_401 {
            events::emit(&ConsoleEvent::SessionExpired);
            nav::redirect_to_login();
        }
        return Err(ApiError::Unauthorized);
    }
    let status = response.status();
    let message = response
        .json::<ApiMessage>()
        .await
        .map(|body| body.message)
        .unwrap_or_else(|_| format!("Request failed with status {status}"));
    Err(ApiError::Server { status, message })
}

async fn decode<T: DeserializeOwned>(response: Response) -> Result<T, ApiError> {
    response.json::<T>().await.map_err(|err| ApiError::Decode(err.to_string()))
}

/// `GET` returning JSON. A `401` redirects to the login page.
pub async fn get_json<T: DeserializeOwned>(url: &str) -> Result<T, ApiError> {
    let response = Request::get(url).header(CSRF_HEADER, CSRF_VALUE).send().await.map_err(network)?;
    decode(check(response, true).await?).await
}

/// Like [`get_json`] but a `401` is just an error value (used for `/api/me`).
pub async fn get_json_quiet<T: DeserializeOwned>(url: &str) -> Result<T, ApiError> {
    let response = Request::get(url).header(CSRF_HEADER, CSRF_VALUE).send().await.map_err(network)?;
    decode(check(response, false).await?).await
}

/// `GET` a static file that is not behind `/api` (an app's own `data/*.json`).
pub async fn get_static_json<T: DeserializeOwned>(url: &str) -> Result<T, ApiError> {
    let response = Request::get(url).send().await.map_err(network)?;
    decode(check(response, true).await?).await
}

/// `POST` a JSON body, expecting JSON back. A `401` here is a normal error
/// (wrong password), so it never redirects.
pub async fn post_json<B: Serialize, T: DeserializeOwned>(url: &str, body: &B) -> Result<T, ApiError> {
    let response = Request::post(url)
        .header(CSRF_HEADER, CSRF_VALUE)
        .json(body)
        .map_err(|err| ApiError::Decode(err.to_string()))?
        .send()
        .await
        .map_err(network)?;
    decode(check(response, false).await?).await
}

/// `POST` with no body and no response body (logout).
pub async fn post_unit(url: &str) -> Result<(), ApiError> {
    let response = Request::post(url).header(CSRF_HEADER, CSRF_VALUE).send().await.map_err(network)?;
    check(response, false).await.map(|_| ())
}
