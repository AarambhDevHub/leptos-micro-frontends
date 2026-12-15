use leptos::prelude::*;
use session::{ConsoleLayout, nav};
use ui_kit::Card;

#[component]
pub fn ForbiddenPage() -> impl IntoView {
    let app = nav::query_param("app").unwrap_or_default();
    let message = StoredValue::new(if app.is_empty() {
        "Your role does not allow you to open this page.".to_string()
    } else {
        format!("Your role does not allow you to open the \u{201c}{app}\u{201d} app.")
    });
    view! {
        <ConsoleLayout current="home">
            <Card title="You do not have access">
                <p>{move || message.get_value()}</p>
                <p class="muted">"Ask an administrator if you need access."</p>
                <p>
                    <a href="/">"Back to the launcher"</a>
                </p>
            </Card>
        </ConsoleLayout>
    }
}
