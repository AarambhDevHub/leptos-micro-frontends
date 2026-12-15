use leptos::prelude::*;
use session::ConsoleLayout;
use ui_kit::Card;

#[component]
pub fn NotFoundPage() -> impl IntoView {
    view! {
        <ConsoleLayout current="home">
            <Card title="Page not found">
                <p class="muted">"That page does not exist."</p>
                <p>
                    <a href="/">"Back to the launcher"</a>
                </p>
            </Card>
        </ConsoleLayout>
    }
}
