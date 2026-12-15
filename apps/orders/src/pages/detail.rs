use leptos::prelude::*;
use leptos_router::{components::A, hooks::use_params_map};
use ui_kit::{Badge, Card, Spinner, money};

use crate::{app::path, state::use_orders};

#[component]
pub fn OrderDetailPage() -> impl IntoView {
    let params = use_params_map();
    let state = use_orders();

    let order = Memo::new(move |_| {
        let id = params.read().get("id")?.parse::<u32>().ok()?;
        state.orders.read().as_ref()?.iter().find(|order| order.id == id).cloned()
    });

    view! {
        <p>
            <A href=path("/")>"← All orders"</A>
        </p>
        {move || match (order.get(), state.orders.with(Option::is_some)) {
            (Some(order), _) => {
                view! {
                    <Card title=format!("Order #{}", order.id)>
                        <dl class="stack">
                            <div>
                                <dt class="muted">"Customer"</dt>
                                <dd>{order.customer.clone()}</dd>
                            </div>
                            <div>
                                <dt class="muted">"Date"</dt>
                                <dd>{order.date.clone()}</dd>
                            </div>
                            <div>
                                <dt class="muted">"Status"</dt>
                                <dd>
                                    <Badge tone=order.status.tone()>{order.status.label()}</Badge>
                                </dd>
                            </div>
                            <div>
                                <dt class="muted">"Total"</dt>
                                <dd class="tile-value">{money(order.amount_cents)}</dd>
                            </div>
                        </dl>
                    </Card>
                }
                    .into_any()
            }
            (None, true) => {
                view! {
                    <Card title="Order not found">
                        <p class="muted">"No order has that number."</p>
                    </Card>
                }
                    .into_any()
            }
            (None, false) => {
                view! {
                    <div class="center-screen">
                        <Spinner />
                    </div>
                }
                    .into_any()
            }
        }}
    }
}
