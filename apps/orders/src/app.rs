use leptos::prelude::*;
use leptos_router::{
    components::{Route, Router, Routes},
    path,
};
use session::ConsoleLayout;
use ui_kit::Card;

use crate::{
    pages::{OrderDetailPage, OrdersPage},
    state::provide_orders,
};

#[cfg(test)]
mod tests {
    use super::path;

    #[test]
    fn links_carry_the_base_path() {
        assert_eq!(path("/1036"), "/apps/orders/1036");
        assert_eq!(path("1036"), "/apps/orders/1036");
        assert_eq!(path("/"), "/apps/orders/");
    }
}

/// Where the gateway mounts this app. Must equal Trunk's `public_url`, the manifest's
/// `base_path` and the compose `BASE_PATH`.
pub const BASE: &str = "/apps/orders";

/// `<A href=...>` uses an absolute href literally (it does NOT add the router base),
/// so every in-app link is built with this helper: `path("/1036")` -> `/apps/orders/1036`.
pub fn path(rest: &str) -> String {
    format!("{BASE}{}", if rest.starts_with('/') { rest.to_string() } else { format!("/{rest}") })
}

#[component]
pub fn App() -> impl IntoView {
    view! {
        <ConsoleLayout current="orders">
            <OrdersRoutes />
        </ConsoleLayout>
    }
}

#[component]
fn OrdersRoutes() -> impl IntoView {
    provide_orders();

    view! {
        // The router base must match Trunk's `public_url` and the gateway prefix.
        <Router base=BASE>
            <Routes fallback=|| {
                view! {
                    <Card title="Order not found">
                        <p class="muted">"There is nothing at this address."</p>
                        <a href=path("/")>"Back to orders"</a>
                    </Card>
                }
            }>
                <Route path=path!("/") view=OrdersPage />
                <Route path=path!("/:id") view=OrderDetailPage />
            </Routes>
        </Router>
    }
}
