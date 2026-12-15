//! Small navigation helpers.

use console_types::AppManifest;

/// Full page navigation. Apps are separate documents, so this is how you move
/// between them.
pub fn navigate(href: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_href(href);
    }
}

/// `"/apps/orders/?page=2"`: the current path plus query string.
pub fn current_path_and_query() -> String {
    let Some(window) = web_sys::window() else { return "/".into() };
    let location = window.location();
    let path = location.pathname().unwrap_or_else(|_| "/".into());
    let search = location.search().unwrap_or_default();
    format!("{path}{search}")
}

pub fn current_path() -> String {
    web_sys::window().and_then(|w| w.location().pathname().ok()).unwrap_or_else(|| "/".into())
}

/// Reads one query parameter from the current URL.
pub fn query_param(name: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(name)
}

fn encode(value: &str) -> String {
    js_sys::encode_uri_component(value).as_string().unwrap_or_default()
}

/// Sends the browser to the login page, remembering where it was.
pub fn redirect_to_login() {
    let path = current_path();
    if path == "/login" {
        return;
    }
    navigate(&format!("/login?next={}", encode(&current_path_and_query())));
}

/// Only allow redirects to paths on *this* site. Prevents open-redirect abuse
/// of `/login?next=https://evil.example`.
pub fn safe_next(next: Option<&str>) -> String {
    match next {
        Some(path)
            if path.starts_with('/')
                && !path.starts_with("//")
                && !path.contains('\\')
                && !path.starts_with("/login") =>
        {
            path.to_string()
        }
        _ => "/".to_string(),
    }
}

/// After login, return to `next` only if the NEW user may open it.
///
/// `apps` is the list from `GET /api/apps`, which the gateway has already filtered
/// by the user's role. A path under `/apps/<name>/` is allowed only when that app
/// is in the list; everything else (for example `/`) is always allowed. Otherwise
/// the user lands on the home page instead of a "forbidden" screen.
pub fn allowed_next(next: &str, apps: &[AppManifest]) -> String {
    if !next.starts_with("/apps/") {
        return next.to_string();
    }
    let path = next.split(['?', '#']).next().unwrap_or(next);
    let path = if path.ends_with('/') { path.to_string() } else { format!("{path}/") };
    if apps.iter().any(|app| path.starts_with(&app.base_path)) { next.to_string() } else { "/".to_string() }
}

#[cfg(test)]
mod tests {
    use console_types::{AppManifest, Role};

    use super::{allowed_next, safe_next};

    fn app(name: &str, min_role: Role) -> AppManifest {
        AppManifest {
            name: name.into(),
            label: name.into(),
            icon: "x".into(),
            description: String::new(),
            base_path: format!("/apps/{name}/"),
            version: "1.0.0".into(),
            min_role,
            order: 1,
            available: true,
        }
    }

    #[test]
    fn keeps_the_page_when_the_user_may_open_it() {
        let apps = vec![app("orders", Role::Viewer), app("analytics", Role::Manager)];
        assert_eq!(allowed_next("/apps/analytics/", &apps), "/apps/analytics/");
        assert_eq!(allowed_next("/apps/orders/1036?x=1", &apps), "/apps/orders/1036?x=1");
        assert_eq!(allowed_next("/apps/analytics", &apps), "/apps/analytics");
    }

    #[test]
    fn goes_home_when_the_role_lacks_access() {
        // A viewer's /api/apps contains only Orders.
        let viewer_apps = vec![app("orders", Role::Viewer)];
        assert_eq!(allowed_next("/apps/analytics/", &viewer_apps), "/");
        assert_eq!(allowed_next("/apps/users/", &viewer_apps), "/");
        assert_eq!(allowed_next("/apps/analyticsX/", &viewer_apps), "/");
        assert_eq!(allowed_next("/apps/orders/", &viewer_apps), "/apps/orders/");
    }

    #[test]
    fn non_app_paths_are_unaffected() {
        assert_eq!(allowed_next("/", &[]), "/");
        assert_eq!(allowed_next("/some/shell/page", &[]), "/some/shell/page");
        assert_eq!(allowed_next("/apps/users/", &[]), "/");
    }

    #[test]
    fn accepts_local_paths() {
        assert_eq!(safe_next(Some("/apps/orders/?page=2")), "/apps/orders/?page=2");
    }

    #[test]
    fn rejects_open_redirects() {
        assert_eq!(safe_next(Some("https://evil.example")), "/");
        assert_eq!(safe_next(Some("//evil.example")), "/");
        assert_eq!(safe_next(Some("/\\evil.example")), "/");
        assert_eq!(safe_next(Some("javascript:alert(1)")), "/");
    }

    #[test]
    fn never_redirects_back_to_login() {
        assert_eq!(safe_next(Some("/login?next=/")), "/");
        assert_eq!(safe_next(None), "/");
    }
}
