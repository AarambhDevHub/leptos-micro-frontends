//! Analytics micro-frontend. Mounted by the gateway at `/apps/analytics/`.

mod chart;
mod model;
mod page;

use leptos::prelude::*;
use session::ConsoleLayout;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(|| {
        view! {
            <ConsoleLayout current="analytics">
                <page::AnalyticsPage />
            </ConsoleLayout>
        }
    });
}
