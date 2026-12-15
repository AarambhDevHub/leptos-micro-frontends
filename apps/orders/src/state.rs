use leptos::{prelude::*, task::spawn_local};
use session::api;

use crate::model::Order;

/// Orders live in memory for the lifetime of this page. In a real system this
/// would be a request to the Orders service; here it is a static JSON file the
/// app ships with, which keeps the demo free of databases.
#[derive(Clone, Copy)]
pub struct OrdersState {
    /// `None` while loading.
    pub orders: RwSignal<Option<Vec<Order>>>,
    pub error: RwSignal<Option<String>>,
}

pub fn provide_orders() -> OrdersState {
    let state = OrdersState { orders: RwSignal::new(None), error: RwSignal::new(None) };

    spawn_local(async move {
        match api::get_static_json::<Vec<Order>>("/apps/orders/data/orders.json").await {
            Ok(list) => state.orders.set(Some(list)),
            Err(err) => state.error.set(Some(err.to_string())),
        }
    });

    provide_context(state);
    state
}

pub fn use_orders() -> OrdersState {
    expect_context::<OrdersState>()
}
