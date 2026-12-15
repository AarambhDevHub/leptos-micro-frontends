use console_types::Role;
use leptos::prelude::*;
use session::{ConsoleLayout, use_apps, use_session};
use ui_kit::{Badge, Card, Tone};

#[component]
pub fn HomePage() -> impl IntoView {
    view! {
        <ConsoleLayout current="home">
            <Launcher />
        </ConsoleLayout>
    }
}

#[component]
fn Launcher() -> impl IntoView {
    let session = use_session();
    let apps = use_apps();

    let greeting =
        move || session.user().map(|user| format!("Welcome back, {}", user.name)).unwrap_or_default();
    let role = move || session.role().map(|role| role.as_str()).unwrap_or("");

    view! {
        <div class="page-head">
            <div>
                <h1>{greeting}</h1>
                <p>"Pick an app. Each one is built, versioned and deployed on its own."</p>
            </div>
        </div>

        <div class="grid grid-3">
            <For each=move || apps.get() key=|app| (app.name.clone(), app.version.clone(), app.available) let(app)>
                {
                    let href = app.base_path.clone();
                    view! {
                        <a class="card app-card" class:app-card-off=!app.available href=href rel="external">
                            <span class="app-card-icon" aria-hidden="true">{app.icon.clone()}</span>
                            <h2>{app.label.clone()}</h2>
                            <p class="muted">{app.description.clone()}</p>
                            <div class="row">
                                <Badge tone=Tone::Info>{format!("v{}", app.version)}</Badge>
                                {(app.min_role > Role::Viewer)
                                    .then(|| {
                                        view! { <Badge tone=Tone::Warning>{format!("{}+", app.min_role.as_str())}</Badge> }
                                    })}
                                {(!app.available)
                                    .then(|| view! { <Badge tone=Tone::Danger>"Unavailable"</Badge> })}
                            </div>
                        </a>
                    }
                }
            </For>
        </div>

        <Show when=move || apps.get().is_empty()>
            <Card>
                <p class="muted">"No apps are available for your role right now."</p>
            </Card>
        </Show>

        <Card title="Your session">
            <p>
                "You are signed in as " <strong>{role}</strong>
                ". The token lives in an HttpOnly cookie owned by the gateway, so none of these apps can read it; they just ask "
                <code class="mono">"/api/me"</code> " who you are."
            </p>
        </Card>
    }
}
