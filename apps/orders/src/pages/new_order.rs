use leptos::prelude::*;
use session::events::{self, ConsoleEvent};
use ui_kit::{Button, ButtonVariant, Modal, TextField, use_toasts};
use web_sys::SubmitEvent;

use crate::{
    model::{FormErrors, Order, OrderStatus, validate_new_order},
    state::use_orders,
};

fn today() -> String {
    // `toISOString()` is always `YYYY-MM-DDTHH:MM:SS.sssZ`.
    js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default().chars().take(10).collect()
}

#[component]
pub fn NewOrderModal(open: RwSignal<bool>) -> impl IntoView {
    let state = use_orders();
    let toasts = use_toasts();

    let customer = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let status = RwSignal::new(OrderStatus::Pending.label().to_string());
    let errors = RwSignal::new(FormErrors::default());

    let close = Callback::new(move |_: ()| {
        open.set(false);
        errors.set(FormErrors::default());
    });

    let on_submit = move |event: SubmitEvent| {
        event.prevent_default();

        let (name, cents) = match validate_new_order(&customer.get_untracked(), &amount.get_untracked()) {
            Ok(valid) => valid,
            Err(found) => {
                errors.set(found);
                return;
            }
        };

        let id = state
            .orders
            .with_untracked(|orders| orders.as_ref().and_then(|list| list.iter().map(|o| o.id).max()))
            .unwrap_or(1000)
            + 1;
        let order = Order {
            id,
            customer: name.clone(),
            amount_cents: cents,
            status: OrderStatus::parse(&status.get_untracked()).unwrap_or(OrderStatus::Pending),
            date: today(),
        };

        state.orders.update(|orders| {
            if let Some(list) = orders {
                list.insert(0, order);
            }
        });

        // Tell the other apps (Analytics listens) without importing them.
        events::emit(&ConsoleEvent::OrderCreated { id, customer: name, amount_cents: cents });

        toasts.success(format!("Order #{id} created"));
        customer.set(String::new());
        amount.set(String::new());
        close.run(());
    };

    view! {
        <Modal open=open title="New order" on_close=close>
            <form class="form" on:submit=on_submit>
                <TextField
                    label="Customer"
                    value=customer
                    error=Signal::derive(move || errors.get().customer)
                />
                <TextField
                    label="Amount (USD)"
                    value=amount
                    placeholder="249.99"
                    error=Signal::derive(move || errors.get().amount)
                />
                <label class="field">
                    <span class="field-label">"Status"</span>
                    <select
                        class="select"
                        prop:value=move || status.get()
                        on:change=move |event| status.set(event_target_value(&event))
                    >
                        {[OrderStatus::Pending, OrderStatus::Paid]
                            .into_iter()
                            .map(|option| view! { <option value=option.label()>{option.label()}</option> })
                            .collect_view()}
                    </select>
                </label>
                <div class="form-actions">
                    <Button variant=ButtonVariant::Ghost on_click=move |_| close.run(())>"Cancel"</Button>
                    <Button kind="submit">"Create order"</Button>
                </div>
            </form>
        </Modal>
    }
}
