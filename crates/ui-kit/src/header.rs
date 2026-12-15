use leptos::prelude::*;

use crate::format::initials;

/// One entry of the top navigation.
#[derive(Clone, Debug, PartialEq)]
pub struct NavItem {
    pub label: String,
    pub href: String,
    pub icon: String,
    pub active: bool,
    /// `false` renders the entry greyed out (the app is down right now).
    pub available: bool,
}

/// The header every app renders, so the product looks continuous even though
/// each app is a separate page load.
#[component]
pub fn AppHeader(
    #[prop(into)] items: Signal<Vec<NavItem>>,
    #[prop(into)] user_name: Signal<String>,
    #[prop(into)] role_label: Signal<String>,
    on_logout: Callback<()>,
    on_toggle_theme: Callback<()>,
) -> impl IntoView {
    view! {
        <header class="app-header">
            <a class="brand" href="/" rel="external">
                <span class="brand-mark" aria-hidden="true">"आ"</span>
                <span class="brand-name">"Aarambh Console"</span>
            </a>

            <nav class="nav" aria-label="Applications">
                <For each=move || items.get() key=|item| item.href.clone() let(item)>
                    {if item.available {
                        view! {
                            <a
                                class="nav-link"
                                class:active=item.active
                                href=item.href.clone()
                                // Each app is a separate document: tell the Leptos router
                                // NOT to intercept the click, so the browser does a full load.
                                rel="external"
                                aria-current=if item.active { "page" } else { "false" }
                            >
                                <span aria-hidden="true">{item.icon.clone()}</span>
                                " "
                                {item.label.clone()}
                            </a>
                        }
                            .into_any()
                    } else {
                        view! {
                            <span class="nav-link nav-link-disabled" title="Temporarily unavailable">
                                <span aria-hidden="true">{item.icon.clone()}</span>
                                " "
                                {item.label.clone()}
                            </span>
                        }
                            .into_any()
                    }}
                </For>
            </nav>

            <div class="header-actions">
                <button
                    class="icon-btn"
                    aria-label="Toggle light and dark theme"
                    title="Toggle theme"
                    on:click=move |_| on_toggle_theme.run(())
                >
                    "◐"
                </button>
                <div class="user-chip" title=move || format!("{} ({})", user_name.get(), role_label.get())>
                    <span class="avatar" aria-hidden="true">{move || initials(&user_name.get())}</span>
                    <span class="user-text">
                        <span class="user-name">{move || user_name.get()}</span>
                        <span class="user-role">{move || role_label.get()}</span>
                    </span>
                </div>
                <button class="btn btn-ghost" on:click=move |_| on_logout.run(())>"Log out"</button>
            </div>
        </header>
    }
}
