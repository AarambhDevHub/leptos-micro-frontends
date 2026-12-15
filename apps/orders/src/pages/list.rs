use console_types::Role;
use leptos::prelude::*;
use leptos_router::components::A;
use session::use_session;
use ui_kit::{Badge, Button, DataTable, Spinner, money};

use super::new_order::NewOrderModal;
use crate::{
    app::path,
    model::{OrderStatus, filter_orders, page_slice, total_pages},
    state::use_orders,
};

const PER_PAGE: usize = 8;

#[component]
pub fn OrdersPage() -> impl IntoView {
    let session = use_session();
    let state = use_orders();

    let search = RwSignal::new(String::new());
    let status = RwSignal::new("all".to_string());
    let page = RwSignal::new(1usize);
    let modal_open = RwSignal::new(false);

    // Any filter change goes back to the first page.
    Effect::new(move |_| {
        search.track();
        status.track();
        page.set(1);
    });

    let filtered = Memo::new(move |_| {
        let wanted = OrderStatus::parse(&status.get());
        state.orders.with(|orders| {
            orders.as_ref().map(|list| filter_orders(list, &search.get(), wanted)).unwrap_or_default()
        })
    });
    let pages = Memo::new(move |_| total_pages(filtered.with(Vec::len), PER_PAGE));
    let visible = Memo::new(move |_| page_slice(&filtered.get(), page.get(), PER_PAGE));

    // UI courtesy only: the server decides what a Viewer may really do.
    let can_create = Signal::derive(move || session.has_role(Role::Manager));

    view! {
        <div class="page-head">
            <div>
                <h1>"Orders"</h1>
                <p>"Own state, own build, own deploy."</p>
            </div>
            <Button
                disabled=Signal::derive(move || !can_create.get())
                title="Managers and admins can create orders"
                on_click=move |_| modal_open.set(true)
            >
                "＋ New order"
            </Button>
        </div>

        <div class="toolbar">
            <input
                class="input"
                type="search"
                placeholder="Search customer or order number"
                aria-label="Search orders"
                prop:value=move || search.get()
                on:input=move |event| search.set(event_target_value(&event))
            />
            <select
                class="select"
                aria-label="Filter by status"
                prop:value=move || status.get()
                on:change=move |event| status.set(event_target_value(&event))
            >
                <option value="all">"All statuses"</option>
                {OrderStatus::ALL
                    .into_iter()
                    .map(|option| view! { <option value=option.label()>{option.label()}</option> })
                    .collect_view()}
            </select>
            <span class="muted">{move || format!("{} orders", filtered.with(Vec::len))}</span>
        </div>

        {move || {
            if let Some(message) = state.error.get() {
                view! { <div class="alert alert-error" role="alert">{message}</div> }.into_any()
            } else if state.orders.with(Option::is_none) {
                view! {
                    <div class="center-screen">
                        <Spinner />
                    </div>
                }
                    .into_any()
            } else {
                view! {
                    <DataTable headers=vec!["Order", "Customer", "Date", "Status", "Total"]>
                        <For each=move || visible.get() key=|order| (order.id, order.status) let(order)>
                            <tr>
                                <td>
                                    <A href=path(&order.id.to_string())>{format!("#{}", order.id)}</A>
                                </td>
                                <td>{order.customer.clone()}</td>
                                <td class="muted">{order.date.clone()}</td>
                                <td>
                                    <Badge tone=order.status.tone()>{order.status.label()}</Badge>
                                </td>
                                <td class="num">{money(order.amount_cents)}</td>
                            </tr>
                        </For>
                    </DataTable>
                }
                    .into_any()
            }
        }}

        <div class="pager">
            <span>{move || format!("Page {} of {}", page.get().min(pages.get()), pages.get())}</span>
            <div class="row">
                <Button
                    variant=ui_kit::ButtonVariant::Secondary
                    disabled=Signal::derive(move || page.get() <= 1)
                    on_click=move |_| page.update(|value| *value = value.saturating_sub(1).max(1))
                >
                    "Previous"
                </Button>
                <Button
                    variant=ui_kit::ButtonVariant::Secondary
                    disabled=Signal::derive(move || page.get() >= pages.get())
                    on_click=move |_| page.update(|value| *value += 1)
                >
                    "Next"
                </Button>
            </div>
        </div>

        <NewOrderModal open=modal_open />
    }
}
