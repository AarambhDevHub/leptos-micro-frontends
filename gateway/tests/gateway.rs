//! End-to-end tests: a real gateway in front of tiny fake micro-frontends.

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, Uri, header},
    response::IntoResponse,
    routing::get,
};
use gateway::{
    AppState, build_app,
    config::{Config, Upstream},
};
use http_body_util::BodyExt;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};

const CSRF: (&str, &str) = ("x-requested-with", "aarambh-console");

fn manifest(name: &str, min_role: &str, order: u32) -> String {
    format!(
        r#"{{"name":"{name}","label":"{name}","icon":"x","description":"d","base_path":"/apps/{name}/","version":"1.0.0","min_role":"{min_role}","order":{order}}}"#
    )
}

/// A fake app: serves its manifest and echoes who the gateway says is calling.
async fn spawn_app(name: &'static str, min_role: &'static str, order: u32) -> Uri {
    let manifest_body = manifest(name, min_role, order);
    let app = Router::new()
        .route(
            &format!("/apps/{name}/manifest.json"),
            get(move || {
                let body = manifest_body.clone();
                async move { ([(header::CONTENT_TYPE, "application/json")], body) }
            }),
        )
        .fallback(move |headers: HeaderMap| async move {
            let role = headers.get("x-user-role").and_then(|v| v.to_str().ok()).unwrap_or("none").to_string();
            format!("app={name} role={role}").into_response()
        });
    serve(app).await
}

async fn serve(app: Router) -> Uri {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}").parse().unwrap()
}

struct Harness {
    base: String,
}

async fn harness() -> Harness {
    let shell = serve(Router::new().fallback(|| async { "SHELL" })).await;
    let orders = spawn_app("orders", "Viewer", 10).await;
    let users = spawn_app("users", "Admin", 30).await;
    // Nothing listens here: simulates an app that is down.
    let down: Uri = "http://127.0.0.1:1".parse().unwrap();

    let config = Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        jwt_secret: "test-secret-test-secret-test-secret-123".into(),
        cookie_secure: false,
        token_ttl: Duration::from_secs(60),
        demo_password: "pw-for-tests".into(),
        shell,
        apps: vec![
            Upstream { name: "orders".into(), base: orders },
            Upstream { name: "users".into(), base: users },
            Upstream { name: "analytics".into(), base: down },
        ],
        manifest_ttl: Duration::from_secs(5),
    };
    let state = AppState::new(config).unwrap();
    let base = serve(build_app(Arc::clone(&state))).await.to_string().trim_end_matches('/').to_string();
    Harness { base }
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

async fn send(method: &str, url: String, headers: &[(&str, &str)], body: Option<&str>) -> Reply {
    let client = Client::builder(TokioExecutor::new()).build_http::<Body>();
    let mut builder = Request::builder().method(method).uri(url);
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    let req = builder.body(body.map(|b| Body::from(b.to_string())).unwrap_or_else(Body::empty)).unwrap();
    let res = client.request(req).await.unwrap();
    let (parts, body) = res.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    Reply { status: parts.status, headers: parts.headers, body: String::from_utf8_lossy(&bytes).into_owned() }
}

async fn login(h: &Harness, email: &str, password: &str) -> Reply {
    let body = format!(r#"{{"email":"{email}","password":"{password}"}}"#);
    send("POST", format!("{}/api/login", h.base), &[CSRF, ("content-type", "application/json")], Some(&body))
        .await
}

/// Logs in and returns the `Cookie` header value for follow-up requests.
async fn session_cookie(h: &Harness, email: &str) -> String {
    let res = login(h, email, "pw-for-tests").await;
    assert_eq!(res.status, StatusCode::OK, "login failed: {}", res.body);
    let set = res.headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    set.split(';').next().unwrap().to_string()
}

#[tokio::test]
async fn health_and_shell_fallback() {
    let h = harness().await;
    assert_eq!(send("GET", format!("{}/healthz", h.base), &[], None).await.body, "ok");
    assert_eq!(send("GET", format!("{}/some/spa/route", h.base), &[], None).await.body, "SHELL");
}

#[tokio::test]
async fn login_sets_http_only_cookie_and_me_works() {
    let h = harness().await;

    let res = login(&h, "admin@aarambh.dev", "pw-for-tests").await;
    assert_eq!(res.status, StatusCode::OK);
    let set = res.headers.get(header::SET_COOKIE).unwrap().to_str().unwrap().to_string();
    assert!(set.contains("HttpOnly"), "cookie must be HttpOnly: {set}");
    assert!(set.contains("SameSite=Lax"), "{set}");
    assert!(set.contains("Path=/"), "{set}");
    assert!(res.body.contains("admin@aarambh.dev") && !res.body.contains("password"));

    let cookie = set.split(';').next().unwrap().to_string();
    let me = send("GET", format!("{}/api/me", h.base), &[("cookie", &cookie)], None).await;
    assert_eq!(me.status, StatusCode::OK);
    assert!(me.body.contains(r#""role":"Admin""#));

    let anon = send("GET", format!("{}/api/me", h.base), &[], None).await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bad_credentials_and_missing_csrf_header_are_rejected() {
    let h = harness().await;
    assert_eq!(login(&h, "admin@aarambh.dev", "wrong").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(login(&h, "nobody@aarambh.dev", "pw-for-tests").await.status, StatusCode::UNAUTHORIZED);

    let no_csrf = send(
        "POST",
        format!("{}/api/login", h.base),
        &[("content-type", "application/json")],
        Some(r#"{"email":"admin@aarambh.dev","password":"pw-for-tests"}"#),
    )
    .await;
    assert_eq!(no_csrf.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn forged_or_tampered_cookie_is_not_a_session() {
    let h = harness().await;
    let cookie = session_cookie(&h, "viewer@aarambh.dev").await;
    let tampered = format!("{cookie}x");
    let res = send("GET", format!("{}/api/me", h.base), &[("cookie", &tampered)], None).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn apps_require_login_and_redirect_browsers() {
    let h = harness().await;
    let html =
        send("GET", format!("{}/apps/orders/list?x=1", h.base), &[("accept", "text/html")], None).await;
    assert_eq!(html.status, StatusCode::FOUND);
    let location = html.headers.get(header::LOCATION).unwrap().to_str().unwrap();
    assert!(location.starts_with("/login?next=/apps/orders/list%3Fx%3D1"), "{location}");

    let asset = send("GET", format!("{}/apps/orders/app.wasm", h.base), &[], None).await;
    assert_eq!(asset.status, StatusCode::UNAUTHORIZED);

    assert_eq!(send("GET", format!("{}/apps/nope/", h.base), &[], None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn roles_are_enforced_on_the_server() {
    let h = harness().await;
    let viewer = session_cookie(&h, "viewer@aarambh.dev").await;
    let admin = session_cookie(&h, "admin@aarambh.dev").await;

    // Viewer may open orders…
    let ok = send("GET", format!("{}/apps/orders/", h.base), &[("cookie", &viewer)], None).await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body, "app=orders role=Viewer");

    // …but not the admin-only users app.
    let denied_html =
        send("GET", format!("{}/apps/users/", h.base), &[("cookie", &viewer), ("accept", "text/html")], None)
            .await;
    assert_eq!(denied_html.status, StatusCode::FOUND);
    assert_eq!(denied_html.headers.get(header::LOCATION).unwrap(), "/forbidden?app=users");
    let denied_api =
        send("GET", format!("{}/apps/users/data/users.json", h.base), &[("cookie", &viewer)], None).await;
    assert_eq!(denied_api.status, StatusCode::FORBIDDEN);

    // Admin is allowed, and a spoofed identity header from the client is overwritten.
    let allowed = send(
        "GET",
        format!("{}/apps/users/", h.base),
        &[("cookie", &admin), ("x-user-role", "Viewer")],
        None,
    )
    .await;
    assert_eq!(allowed.status, StatusCode::OK);
    assert_eq!(allowed.body, "app=users role=Admin");
}

#[tokio::test]
async fn app_registry_is_filtered_by_role_and_skips_apps_that_are_down() {
    let h = harness().await;
    let viewer = session_cookie(&h, "viewer@aarambh.dev").await;
    let admin = session_cookie(&h, "admin@aarambh.dev").await;

    let v = send("GET", format!("{}/api/apps", h.base), &[("cookie", &viewer)], None).await;
    let v: serde_json::Value = serde_json::from_str(&v.body).unwrap();
    let names: Vec<&str> = v.as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["orders"]);

    let a = send("GET", format!("{}/api/apps", h.base), &[("cookie", &admin)], None).await;
    let a: serde_json::Value = serde_json::from_str(&a.body).unwrap();
    let names: Vec<&str> = a.as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["orders", "users"], "analytics is down and never cached, so it is omitted");
    assert_eq!(a[0]["available"], true);

    assert_eq!(send("GET", format!("{}/api/apps", h.base), &[], None).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_app_that_is_down_does_not_take_the_others_with_it() {
    let h = harness().await;
    let admin = session_cookie(&h, "admin@aarambh.dev").await;

    let down = send(
        "GET",
        format!("{}/apps/analytics/", h.base),
        &[("cookie", &admin), ("accept", "text/html")],
        None,
    )
    .await;
    assert_eq!(down.status, StatusCode::SERVICE_UNAVAILABLE);

    let up = send("GET", format!("{}/apps/orders/", h.base), &[("cookie", &admin)], None).await;
    assert_eq!(up.status, StatusCode::OK);
}

#[tokio::test]
async fn logout_clears_the_cookie_and_unknown_api_routes_404() {
    let h = harness().await;
    let res = send("POST", format!("{}/api/logout", h.base), &[CSRF], None).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let set = res.headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(set.contains("console_session=") && (set.contains("Max-Age=0") || set.contains("1970")), "{set}");

    assert_eq!(send("GET", format!("{}/api/nope", h.base), &[], None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn responses_carry_baseline_security_headers() {
    let h = harness().await;
    let res = send("GET", format!("{}/healthz", h.base), &[], None).await;
    assert_eq!(res.headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(res.headers.get("x-frame-options").unwrap(), "SAMEORIGIN");
    assert_eq!(res.headers.get("referrer-policy").unwrap(), "same-origin");
}

/// Trunk's live-reload socket must tunnel through the gateway, and only for signed-in users.
#[tokio::test]
async fn websocket_upgrades_are_tunnelled_and_require_a_session() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    // A raw upstream: serves the manifest over HTTP and echoes bytes after a 101.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_addr = listener.local_addr().unwrap();
    let manifest_body = manifest("orders", "Viewer", 10);
    tokio::spawn(async move {
        loop {
            let (mut conn, _) = listener.accept().await.unwrap();
            let manifest_body = manifest_body.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = conn.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                if head.contains("upgrade: websocket") {
                    conn.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n")
                        .await
                        .unwrap();
                    while let Ok(n) = conn.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        let mut echo = b"echo:".to_vec();
                        echo.extend_from_slice(&buf[..n]);
                        conn.write_all(&echo).await.unwrap();
                    }
                } else {
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        manifest_body.len(),
                        manifest_body
                    );
                    conn.write_all(response.as_bytes()).await.unwrap();
                }
            });
        }
    });

    let config = Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        jwt_secret: "test-secret-test-secret-test-secret-123".into(),
        cookie_secure: false,
        token_ttl: Duration::from_secs(60),
        demo_password: "pw-for-tests".into(),
        shell: format!("http://{upstream_addr}").parse().unwrap(),
        apps: vec![Upstream {
            name: "orders".into(),
            base: format!("http://{upstream_addr}").parse().unwrap(),
        }],
        manifest_ttl: Duration::from_secs(5),
    };
    let gateway = serve(build_app(AppState::new(config).unwrap())).await;
    let h = Harness { base: gateway.to_string().trim_end_matches('/').to_string() };
    let addr = gateway.authority().unwrap().to_string();
    let cookie = session_cookie(&h, "viewer@aarambh.dev").await;

    let upgrade = |cookie: &str| {
        format!(
            "GET /apps/orders/.__trunk_ws HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{cookie}\r\n"
        )
    };

    // Signed in: 101, then bytes flow both ways.
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    stream.write_all(upgrade(&format!("Cookie: {cookie}\r\n")).as_bytes()).await.unwrap();
    let mut buf = vec![0u8; 4096];
    let n = tokio::time::timeout(Duration::from_secs(3), stream.read(&mut buf)).await.unwrap().unwrap();
    assert!(String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 101"));
    stream.write_all(b"ping").await.unwrap();
    let n = tokio::time::timeout(Duration::from_secs(3), stream.read(&mut buf)).await.unwrap().unwrap();
    assert_eq!(&buf[..n], b"echo:ping");

    // Anonymous: refused before reaching the upstream.
    let mut anon = TcpStream::connect(&addr).await.unwrap();
    anon.write_all(upgrade("").as_bytes()).await.unwrap();
    let n = tokio::time::timeout(Duration::from_secs(3), anon.read(&mut buf)).await.unwrap().unwrap();
    assert!(String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 401"));
}
