use console_types::AppManifest;
use leptos::{prelude::*, task::spawn_local};
use ui_kit::{
    AppHeader, NavItem, Spinner, ToastHost, provide_toasts,
    theme::{apply_stored_theme, apply_theme, toggle_theme},
};

use crate::{
    api,
    events::{self, ConsoleEvent},
    nav,
    session_state::{SessionState, provide_session},
};

/// The apps this user may open, as published by the gateway.
#[derive(Clone, Copy)]
pub struct Apps(pub RwSignal<Vec<AppManifest>>);

pub fn use_apps() -> RwSignal<Vec<AppManifest>> {
    expect_context::<Apps>().0
}

/// Wrap any page in this to get the whole "one product" experience:
///
/// * loads the session and sends anonymous visitors to the login page
/// * renders the shared header with navigation generated from `/api/apps`
/// * hosts toasts and keeps theme + logout in sync across tabs
///
/// `current` is the app's manifest `name` (or `"home"`) and highlights its tab.
#[component]
pub fn ConsoleLayout(#[prop(into)] current: String, children: ChildrenFn) -> impl IntoView {
    apply_stored_theme();
    let session = provide_session();
    provide_toasts();

    let apps = RwSignal::new(Vec::<AppManifest>::new());
    provide_context(Apps(apps));

    // React to what other tabs and apps tell us.
    events::listen(move |event| match event {
        ConsoleEvent::Logout | ConsoleEvent::SessionExpired => nav::redirect_to_login(),
        ConsoleEvent::ThemeChanged { theme } => apply_theme(&theme),
        ConsoleEvent::OrderCreated { .. } => {}
    });

    // Once we know who the user is, load their navigation; if nobody, go log in.
    Effect::new(move |_| match session.state.get() {
        SessionState::Authenticated(_) => {
            spawn_local(async move {
                if let Ok(list) = api::get_json::<Vec<AppManifest>>("/api/apps").await {
                    apps.set(list);
                }
            });
        }
        SessionState::Anonymous => nav::redirect_to_login(),
        _ => {}
    });

    let nav_items = Memo::new(move |_| {
        let mut items = vec![NavItem {
            label: "Home".into(),
            href: "/".into(),
            icon: "🏠".into(),
            active: current == "home",
            available: true,
        }];
        items.extend(apps.get().into_iter().map(|app| NavItem {
            active: app.name == current,
            label: app.label,
            href: app.base_path,
            icon: app.icon,
            available: app.available,
        }));
        items
    });

    let on_logout = Callback::new(move |_: ()| {
        spawn_local(async move {
            let _ = api::post_unit("/api/logout").await;
            events::emit(&ConsoleEvent::Logout);
            nav::navigate("/login");
        });
    });

    let on_toggle_theme = Callback::new(move |_: ()| {
        let theme = toggle_theme();
        events::emit(&ConsoleEvent::ThemeChanged { theme });
    });

    view! {
        {move || match session.state.get() {
            SessionState::Loading => {
                view! {
                    <div class="center-screen">
                        <Spinner />
                    </div>
                }
                    .into_any()
            }
            SessionState::Anonymous => {
                view! {
                    <div class="center-screen">
                        <p class="muted">"Redirecting to sign in…"</p>
                    </div>
                }
                    .into_any()
            }
            SessionState::Failed(message) => {
                view! {
                    <div class="center-screen">
                        <div class="alert alert-error">{format!("Cannot reach the console: {message}")}</div>
                    </div>
                }
                    .into_any()
            }
            SessionState::Authenticated(user) => {
                view! {
                    <AppHeader
                        items=nav_items
                        user_name=user.name.clone()
                        role_label=user.role.as_str()
                        on_logout=on_logout
                        on_toggle_theme=on_toggle_theme
                    />
                    <main class="page">{children()}</main>
                }
                    .into_any()
            }
        }}
        <ToastHost />
    }
}
