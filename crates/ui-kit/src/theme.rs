//! Light/dark theme handling.
//!
//! The theme is an attribute on `<html data-theme="light|dark">`. Without the
//! attribute the CSS follows the operating system (`prefers-color-scheme`).
//! The choice is remembered in `localStorage`; every access is fallible
//! because storage can be blocked (private windows, embedded previews).

const KEY: &str = "console-theme";

fn root() -> Option<web_sys::Element> {
    web_sys::window()?.document()?.document_element()
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn system_prefers_dark() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        .map(|query| query.matches())
        .unwrap_or(false)
}

/// The theme currently on screen: `"light"` or `"dark"`.
pub fn current_theme() -> String {
    if let Some(value) = root().and_then(|el| el.get_attribute("data-theme"))
        && (value == "light" || value == "dark")
    {
        return value;
    }
    if system_prefers_dark() { "dark".into() } else { "light".into() }
}

/// Applies a theme to the page without storing it.
pub fn apply_theme(theme: &str) {
    if let Some(el) = root() {
        let _ = el.set_attribute("data-theme", theme);
    }
}

/// Applies the remembered theme, if any. Call once at start-up.
pub fn apply_stored_theme() {
    if let Some(theme) = storage().and_then(|s| s.get_item(KEY).ok().flatten())
        && (theme == "light" || theme == "dark")
    {
        apply_theme(&theme);
    }
}

/// Applies and remembers a theme.
pub fn set_theme(theme: &str) {
    apply_theme(theme);
    if let Some(store) = storage() {
        let _ = store.set_item(KEY, theme);
    }
}

/// Flips light/dark, remembers the choice and returns the new theme.
pub fn toggle_theme() -> String {
    let next = if current_theme() == "dark" { "light" } else { "dark" };
    set_theme(next);
    next.to_string()
}
