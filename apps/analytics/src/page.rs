use leptos::{prelude::*, task::spawn_local};
use session::{
    api,
    events::{self, ConsoleEvent},
};
use ui_kit::{Badge, Card, Spinner, Tone, money, thousands};

use crate::{
    chart::BarChart,
    model::{DayStat, last_days, short_date, totals},
};

#[component]
pub fn AnalyticsPage() -> impl IntoView {
    let stats = RwSignal::new(None::<Vec<DayStat>>);
    let error = RwSignal::new(None::<String>);
    let range = RwSignal::new(14usize);

    spawn_local(async move {
        match api::get_static_json::<Vec<DayStat>>("/apps/analytics/data/analytics.json").await {
            Ok(list) => stats.set(Some(list)),
            Err(err) => error.set(Some(err.to_string())),
        }
    });

    // Derived state: recomputed only when `stats` or `range` change.
    let window = Memo::new(move |_| {
        stats.with(|stats| stats.as_ref().map(|all| last_days(all, range.get()).to_vec()).unwrap_or_default())
    });
    let summary = Memo::new(move |_| window.with(|days| totals(days)));
    let revenue_values = Memo::new(move |_| {
        window.with(|days| days.iter().map(|d| d.revenue_cents as f64 / 100.0).collect::<Vec<_>>())
    });
    let labels =
        Memo::new(move |_| window.with(|days| days.iter().map(|d| short_date(&d.date)).collect::<Vec<_>>()));

    // Orders created in the Orders app (in another tab) arrive here live.
    let live_orders = RwSignal::new(0u32);
    let live_cents = RwSignal::new(0u64);
    events::listen(move |event| {
        if let ConsoleEvent::OrderCreated { amount_cents, .. } = event {
            live_orders.update(|count| *count += 1);
            live_cents.update(|total| *total += amount_cents);
        }
    });

    view! {
        <div class="page-head">
            <div>
                <h1>"Analytics"</h1>
                <p>"A separate app with its own bundle, state and release cycle."</p>
            </div>
            <label class="row">
                <span class="muted">"Range"</span>
                <select
                    class="select"
                    aria-label="Date range"
                    on:change=move |event| range.set(event_target_value(&event).parse().unwrap_or(14))
                    prop:value=move || range.get().to_string()
                >
                    <option value="7">"Last 7 days"</option>
                    <option value="14">"Last 14 days"</option>
                    <option value="30">"Last 30 days"</option>
                </select>
            </label>
        </div>

        {move || {
            if let Some(message) = error.get() {
                return view! { <div class="alert alert-error" role="alert">{message}</div> }.into_any();
            }
            if stats.with(Option::is_none) {
                return view! {
                    <div class="center-screen">
                        <Spinner />
                    </div>
                }
                    .into_any();
            }
            view! {
                <div class="grid grid-4">
                    <Card>
                        <div class="tile">
                            <span class="tile-label">"Revenue"</span>
                            <span class="tile-value">{move || money(summary.get().revenue_cents)}</span>
                        </div>
                    </Card>
                    <Card>
                        <div class="tile">
                            <span class="tile-label">"Visits"</span>
                            <span class="tile-value">{move || thousands(summary.get().visits)}</span>
                        </div>
                    </Card>
                    <Card>
                        <div class="tile">
                            <span class="tile-label">"Orders"</span>
                            <span class="tile-value">{move || thousands(summary.get().orders)}</span>
                        </div>
                    </Card>
                    <Card>
                        <div class="tile">
                            <span class="tile-label">"Conversion"</span>
                            <span class="tile-value">{move || format!("{:.1}%", summary.get().conversion_percent)}</span>
                        </div>
                    </Card>
                </div>

                <Card title="Revenue per day (USD)">
                    <BarChart
                        values=revenue_values
                        labels=labels
                        description="Bar chart of daily revenue in US dollars"
                    />
                </Card>
            }
                .into_any()
        }}

        <Card title="Live from the Orders app">
            <div class="row">
                <Badge tone=Tone::Info>"BroadcastChannel"</Badge>
                <span>
                    {move || format!("{} new orders worth {}", live_orders.get(), money(live_cents.get()))}
                </span>
            </div>
            <p class="muted">
                "Open the Orders app in another tab and create an order. This app never imports Orders; it only listens for a message."
            </p>
        </Card>
    }
}
