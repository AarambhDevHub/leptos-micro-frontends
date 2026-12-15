//! Runtime configuration, read from environment variables.

use std::{net::SocketAddr, time::Duration};

use axum::http::Uri;

/// One backend that serves a micro-frontend under `/apps/<name>/`.
#[derive(Debug, Clone)]
pub struct Upstream {
    pub name: String,
    /// Scheme + authority only, e.g. `http://orders:80`.
    pub base: Uri,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub jwt_secret: String,
    pub cookie_secure: bool,
    pub token_ttl: Duration,
    /// Password for the three seeded demo users. Teaching setup only.
    pub demo_password: String,
    pub shell: Uri,
    pub apps: Vec<Upstream>,
    pub manifest_ttl: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("invalid value for {name}: {reason}")]
    Invalid { name: &'static str, reason: String },
    #[error("JWT_SECRET must be set and at least 32 characters long")]
    WeakSecret,
}

fn parse_upstream(name: &str, raw: &str) -> Result<Uri, ConfigError> {
    let uri: Uri = raw.parse().map_err(|e: axum::http::uri::InvalidUri| ConfigError::Invalid {
        name: "upstream",
        reason: format!("{name}={raw}: {e}"),
    })?;
    if uri.scheme().is_none() || uri.authority().is_none() {
        return Err(ConfigError::Invalid {
            name: "upstream",
            reason: format!("{name}={raw}: expected http://host:port"),
        });
    }
    Ok(uri)
}

/// Parses `orders=http://orders:80,analytics=http://analytics:80`.
pub fn parse_apps(raw: &str) -> Result<Vec<Upstream>, ConfigError> {
    raw.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, url) = part.split_once('=').ok_or_else(|| ConfigError::Invalid {
                name: "APPS",
                reason: format!("`{part}` is not name=url"),
            })?;
            let name = name.trim();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err(ConfigError::Invalid {
                    name: "APPS",
                    reason: format!("`{name}` must be alphanumeric (dashes allowed)"),
                });
            }
            Ok(Upstream { name: name.to_string(), base: parse_upstream(name, url.trim())? })
        })
        .collect()
}

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let jwt_secret = std::env::var("JWT_SECRET").map_err(|_| ConfigError::WeakSecret)?;
        if jwt_secret.len() < 32 {
            return Err(ConfigError::WeakSecret);
        }

        let bind = env_or("BIND", "0.0.0.0:8080").parse().map_err(|e: std::net::AddrParseError| {
            ConfigError::Invalid { name: "BIND", reason: e.to_string() }
        })?;

        let ttl_secs: u64 =
            env_or("TOKEN_TTL_SECS", "3600").parse().map_err(|e: std::num::ParseIntError| {
                ConfigError::Invalid { name: "TOKEN_TTL_SECS", reason: e.to_string() }
            })?;

        // Defaults point at the `trunk serve` dev servers (see scripts/dev.sh).
        let apps = parse_apps(&env_or(
            "APPS",
            "orders=http://127.0.0.1:4101,analytics=http://127.0.0.1:4102,users=http://127.0.0.1:4103",
        ))?;

        Ok(Self {
            bind,
            jwt_secret,
            cookie_secure: env_or("COOKIE_SECURE", "false") == "true",
            token_ttl: Duration::from_secs(ttl_secs),
            demo_password: env_or("DEMO_PASSWORD", "aarambh123"),
            shell: parse_upstream("shell", &env_or("SHELL_UPSTREAM", "http://127.0.0.1:4100"))?,
            apps,
            manifest_ttl: Duration::from_secs(15),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_app_list() {
        let apps = parse_apps("orders=http://orders:80, users=http://127.0.0.1:4103").unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "orders");
        assert_eq!(apps[1].base.authority().unwrap().as_str(), "127.0.0.1:4103");
    }

    #[test]
    fn rejects_bad_entries() {
        assert!(parse_apps("orders").is_err());
        assert!(parse_apps("bad name=http://x:1").is_err());
        assert!(parse_apps("orders=not-a-url").is_err());
    }
}
