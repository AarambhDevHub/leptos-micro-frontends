//! Users micro-frontend. Mounted by the gateway at `/apps/users/`.

mod model;
mod page;

use leptos::prelude::*;
use session::ConsoleLayout;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(|| {
        view! {
            <ConsoleLayout current="users">
                <page::UsersPage />
            </ConsoleLayout>
        }
    });
}
