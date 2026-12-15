use console_types::{AppManifest, LoginRequest, User};
use leptos::{prelude::*, task::spawn_local};
use session::{
    api::{self, ApiError},
    nav,
};
use ui_kit::{Button, ButtonVariant, TextField, theme::apply_stored_theme};
use web_sys::SubmitEvent;

/// The gateway seeds these three accounts (see `DEMO_PASSWORD`).
const DEMO_PASSWORD: &str = "aarambh123";
const DEMO_ACCOUNTS: [(&str, &str); 3] =
    [("admin@aarambh.dev", "Admin"), ("manager@aarambh.dev", "Manager"), ("viewer@aarambh.dev", "Viewer")];

/// Where to send the user after signing in: back to `next` only if THIS user's role
/// may open it, otherwise the home page. (`/api/apps` is already filtered by role.)
async fn destination(next: String) -> String {
    if !next.starts_with("/apps/") {
        return next;
    }
    match api::get_json::<Vec<AppManifest>>("/api/apps").await {
        Ok(apps) => nav::allowed_next(&next, &apps),
        Err(_) => "/".to_string(),
    }
}

#[component]
pub fn LoginPage() -> impl IntoView {
    apply_stored_theme();

    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);

    // Where to go after signing in. `safe_next` refuses anything off-site.
    let next = nav::safe_next(nav::query_param("next").as_deref());

    // Already signed in? Skip the form.
    {
        let next = next.clone();
        spawn_local(async move {
            if api::get_json_quiet::<User>("/api/me").await.is_ok() {
                nav::navigate(&destination(next).await);
            }
        });
    }

    let on_submit = {
        let next = next.clone();
        move |event: SubmitEvent| {
            event.prevent_default();
            if busy.get_untracked() {
                return;
            }
            busy.set(true);
            error.set(None);

            let request = LoginRequest { email: email.get_untracked(), password: password.get_untracked() };
            let next = next.clone();
            spawn_local(async move {
                match api::post_json::<_, User>("/api/login", &request).await {
                    Ok(_) => nav::navigate(&destination(next).await),
                    Err(ApiError::Unauthorized) => {
                        error.set(Some("Invalid email or password".into()));
                        busy.set(false);
                    }
                    Err(other) => {
                        error.set(Some(other.to_string()));
                        busy.set(false);
                    }
                }
            });
        }
    };

    view! {
        <div class="login-wrap">
            <div class="card login-card">
                <div class="login-brand">
                    <span class="brand-mark" aria-hidden="true">"आ"</span>
                    <h1>"Aarambh Console"</h1>
                    <p class="muted">"One login for every app."</p>
                </div>

                <form class="form" on:submit=on_submit>
                    <TextField label="Email" value=email input_type="email" autocomplete="username" />
                    <TextField
                        label="Password"
                        value=password
                        input_type="password"
                        autocomplete="current-password"
                    />
                    {move || {
                        error
                            .get()
                            .map(|message| view! { <div class="alert alert-error" role="alert">{message}</div> })
                    }}
                    <Button kind="submit" disabled=busy>
                        {move || if busy.get() { "Signing in…" } else { "Sign in" }}
                    </Button>
                </form>

                <div class="demo-list">
                    <p class="muted">
                        "Demo accounts. Password is " <code class="mono">{DEMO_PASSWORD}</code> "."
                    </p>
                    {DEMO_ACCOUNTS
                        .into_iter()
                        .map(|(address, label)| {
                            view! {
                                <Button
                                    variant=ButtonVariant::Secondary
                                    on_click=move |_| {
                                        email.set(address.to_string());
                                        password.set(DEMO_PASSWORD.to_string());
                                    }
                                >
                                    <span>{label}</span>
                                    <span class="muted mono">{address}</span>
                                </Button>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
        </div>
    }
}
