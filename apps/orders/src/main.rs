//! Orders micro-frontend. Mounted by the gateway at `/apps/orders/`.

mod app;
mod model;
mod pages;
mod state;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
