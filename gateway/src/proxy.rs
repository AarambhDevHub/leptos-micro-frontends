//! Reverse proxy.
//!
//! * `/apps/<name>/…`  -> the app's own server (login + role required)
//! * everything else   -> the shell
//!
//! Path prefixes are forwarded **unchanged**: every app is built with
//! `--public-url /apps/<name>/` and serves itself under that prefix, so its
//! assets resolve the same way in dev (`trunk serve`), behind this gateway and
//! in production.

use std::sync::Arc;

use axum::{
    body::Body,
    extract::{Request, State},
    http::{
        HeaderMap, HeaderName, HeaderValue, StatusCode, Uri,
        header::{ACCEPT, CONNECTION, CONTENT_TYPE, HOST, LOCATION, UPGRADE},
    },
    response::{IntoResponse, Response},
};
use axum_extra::extract::cookie::CookieJar;
use console_types::User;
use hyper_util::rt::TokioIo;

use crate::{AppState, auth::user_from_jar};

const HOP_BY_HOP: [&str; 8] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

fn wants_html(headers: &HeaderMap) -> bool {
    headers.get(ACCEPT).and_then(|v| v.to_str().ok()).map(|v| v.contains("text/html")).unwrap_or(false)
}

/// Minimal percent-encoding for the `next` query parameter.
fn encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn redirect(to: &str) -> Response {
    let mut res = Response::new(Body::empty());
    *res.status_mut() = StatusCode::FOUND;
    if let Ok(value) = HeaderValue::from_str(to) {
        res.headers_mut().insert(LOCATION, value);
    }
    res
}

fn error_page(status: StatusCode, html: bool, message: &str) -> Response {
    if html {
        let body = format!(
            "<!doctype html><meta charset=utf-8><title>{status}</title>\
             <body style=\"font-family:system-ui;padding:3rem;max-width:40rem;margin:auto\">\
             <h1>{status}</h1><p>{message}</p><p><a href=\"/\">Back to the console</a></p></body>"
        );
        (status, [(CONTENT_TYPE, "text/html; charset=utf-8")], body).into_response()
    } else {
        (status, message.to_string()).into_response()
    }
}

/// The fallback handler: decides where a request goes and who may make it.
pub async fn gateway_fallback(State(state): State<Arc<AppState>>, jar: CookieJar, req: Request) -> Response {
    let html = wants_html(req.headers());
    let path = req.uri().path().to_string();

    // `/apps/<name>/...`
    if let Some(rest) = path.strip_prefix("/apps/") {
        let name = rest.split('/').next().unwrap_or_default();
        let Some(upstream) = state.config.apps.iter().find(|u| u.name == name).cloned() else {
            return error_page(StatusCode::NOT_FOUND, html, "Unknown app");
        };

        let Some(user) = user_from_jar(&state, &jar) else {
            if html {
                let next = req.uri().path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
                return redirect(&format!("/login?next={}", encode_component(next)));
            }
            return error_page(StatusCode::UNAUTHORIZED, false, "Authentication required");
        };

        // Role enforcement lives here, on the server. The UI check in each app is cosmetic.
        match state.registry.get(&state, &upstream).await {
            Some(manifest) if user.role < manifest.min_role => {
                if html {
                    return redirect(&format!("/forbidden?app={name}"));
                }
                return error_page(StatusCode::FORBIDDEN, false, "Your role may not open this app");
            }
            Some(manifest) if !manifest.available => {
                return error_page(
                    StatusCode::SERVICE_UNAVAILABLE,
                    html,
                    "This app is temporarily unavailable",
                );
            }
            Some(_) => {}
            None => {
                return error_page(
                    StatusCode::SERVICE_UNAVAILABLE,
                    html,
                    "This app is temporarily unavailable",
                );
            }
        }

        return forward(&state, &upstream.base, req, Some(&user)).await;
    }

    // Everything else is the shell (login page, launcher, 404…).
    forward(&state, &state.config.shell, req, user_from_jar(&state, &jar).as_ref()).await
}

fn rewrite_uri(base: &Uri, original: &Uri) -> Option<Uri> {
    Uri::builder()
        .scheme(base.scheme()?.clone())
        .authority(base.authority()?.clone())
        .path_and_query(original.path_and_query()?.clone())
        .build()
        .ok()
}

async fn forward(state: &AppState, base: &Uri, mut req: Request, user: Option<&User>) -> Response {
    let html = wants_html(req.headers());
    let is_upgrade = req.headers().contains_key(UPGRADE);
    let client_upgrade = is_upgrade.then(|| hyper::upgrade::on(&mut req));

    let (mut parts, body) = req.into_parts();
    let Some(uri) = rewrite_uri(base, &parts.uri) else {
        return error_page(StatusCode::BAD_GATEWAY, html, "Bad upstream address");
    };
    let original_host = parts.headers.get(HOST).cloned();
    parts.uri = uri;

    // Never trust identity headers that came from the outside world.
    for name in ["x-user-id", "x-user-role", "x-forwarded-host"] {
        parts.headers.remove(name);
    }
    parts.headers.remove(HOST);
    for name in HOP_BY_HOP {
        if is_upgrade && (name == "upgrade" || name == "connection") {
            continue;
        }
        parts.headers.remove(name);
    }
    if is_upgrade {
        parts.headers.insert(CONNECTION, HeaderValue::from_static("upgrade"));
    }
    if let Some(host) = original_host {
        parts.headers.insert(HeaderName::from_static("x-forwarded-host"), host);
    }
    if let Some(user) = user {
        if let Ok(v) = HeaderValue::from_str(&user.id.to_string()) {
            parts.headers.insert(HeaderName::from_static("x-user-id"), v);
        }
        parts
            .headers
            .insert(HeaderName::from_static("x-user-role"), HeaderValue::from_static(user.role.as_str()));
    }

    let outgoing = Request::from_parts(parts, body);
    let mut response = match state.client.request(outgoing).await {
        Ok(res) => res,
        Err(err) => {
            tracing::warn!(%err, upstream = %base, "upstream request failed");
            return error_page(StatusCode::BAD_GATEWAY, html, "The app did not respond");
        }
    };

    if response.status() == StatusCode::SWITCHING_PROTOCOLS
        && let Some(client_upgrade) = client_upgrade
    {
        let upstream_upgrade = hyper::upgrade::on(&mut response);
        tokio::spawn(async move {
            match tokio::try_join!(client_upgrade, upstream_upgrade) {
                Ok((client, upstream)) => {
                    let mut client = TokioIo::new(client);
                    let mut upstream = TokioIo::new(upstream);
                    let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
                }
                Err(err) => tracing::debug!(%err, "websocket upgrade failed"),
            }
        });
    }

    let (mut parts, body) = response.into_parts();
    for name in HOP_BY_HOP {
        if parts.status == StatusCode::SWITCHING_PROTOCOLS && (name == "upgrade" || name == "connection") {
            continue;
        }
        parts.headers.remove(name);
    }
    Response::from_parts(parts, Body::new(body))
}
