use gateway::{AppState, build_app, config::Config};
use tracing_subscriber::{EnvFilter, fmt};

/// `gateway healthcheck`: used by Docker's HEALTHCHECK (the slim image has no curl).
fn healthcheck() -> ! {
    use std::{
        io::{Read, Write},
        net::TcpStream,
        time::Duration,
    };

    let bind = std::env::var("BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let port = bind.rsplit(':').next().unwrap_or("8080");
    let healthy = TcpStream::connect(format!("127.0.0.1:{port}"))
        .and_then(|mut stream| {
            stream.set_read_timeout(Some(Duration::from_secs(2)))?;
            stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
            let mut response = String::new();
            stream.read_to_string(&mut response)?;
            Ok(response.starts_with("HTTP/1.1 200"))
        })
        .unwrap_or(false);
    std::process::exit(if healthy { 0 } else { 1 });
}

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        healthcheck();
    }

    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("gateway=info,tower_http=info")),
        )
        .init();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            eprintln!("configuration error: {err}");
            std::process::exit(2);
        }
    };

    let bind = config.bind;
    tracing::info!(shell = %config.shell, apps = ?config.apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), "starting gateway");

    let state = AppState::new(config).expect("failed to seed users");
    let app = build_app(state);

    let listener = tokio::net::TcpListener::bind(bind).await.expect("failed to bind");
    tracing::info!("listening on http://{bind}");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("shutting down");
        })
        .await
        .expect("server error");
}
