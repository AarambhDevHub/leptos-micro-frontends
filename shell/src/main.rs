//! The console shell.
//!
//! The shell owns three things: the login page, the app launcher and the
//! error pages. Everything else lives in the micro-frontends under `/apps/*`.

mod app;
mod pages;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
