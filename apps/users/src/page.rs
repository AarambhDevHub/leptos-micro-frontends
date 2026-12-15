use console_types::Role;
use leptos::{prelude::*, task::spawn_local};
use session::{api, use_session};
use ui_kit::{Badge, Card, DataTable, Spinner, Tone, use_toasts};

use crate::model::{UserRow, set_role};

#[component]
pub fn UsersPage() -> impl IntoView {
    let session = use_session();

    // The gateway already refuses non-admins at `/apps/users/*`. This check is
    // the second, purely cosmetic layer: a friendly message instead of a blank page.
    view! {
        <Show
            when=move || session.has_role(Role::Admin)
            fallback=|| {
                view! {
                    <Card title="Administrators only">
                        <p class="muted">"Your role cannot manage users."</p>
                    </Card>
                }
            }
        >
            <UserTable />
        </Show>
    }
}

#[component]
fn UserTable() -> impl IntoView {
    let toasts = use_toasts();
    let users = RwSignal::new(None::<Vec<UserRow>>);
    let error = RwSignal::new(None::<String>);

    spawn_local(async move {
        match api::get_static_json::<Vec<UserRow>>("/apps/users/data/users.json").await {
            Ok(list) => users.set(Some(list)),
            Err(err) => error.set(Some(err.to_string())),
        }
    });

    let change_role = move |id: u32, value: String| {
        let Some(role) = Role::parse(&value) else { return };
        let mut applied = false;
        users.update(|list| {
            if let Some(list) = list {
                applied = set_role(list, id, role);
            }
        });
        if applied {
            toasts.success(format!("Role changed to {}", role.as_str()));
        } else {
            toasts.error("The last administrator cannot be demoted");
            // Re-render the row so the select snaps back to the real value.
            users.update(|_| {});
        }
    };

    view! {
        <div class="page-head">
            <div>
                <h1>"Users"</h1>
                <p>"Role changes here are local to the demo data."</p>
            </div>
        </div>

        {move || {
            if let Some(message) = error.get() {
                return view! { <div class="alert alert-error" role="alert">{message}</div> }.into_any();
            }
            if users.with(Option::is_none) {
                return view! {
                    <div class="center-screen">
                        <Spinner />
                    </div>
                }
                    .into_any();
            }
            view! {
                <DataTable headers=vec!["Name", "Email", "Role", "Status"]>
                    <For
                        each=move || users.get().unwrap_or_default()
                        key=|user| (user.id, user.role)
                        let(user)
                    >
                        {
                            let id = user.id;
                            let current = user.role;
                            view! {
                                <tr>
                                    <td>{user.name.clone()}</td>
                                    <td class="muted">{user.email.clone()}</td>
                                    <td>
                                        <select
                                            class="select"
                                            aria-label=format!("Role for {}", user.name)
                                            on:change=move |event| change_role(id, event_target_value(&event))
                                        >
                                            {Role::ALL
                                                .into_iter()
                                                .map(|option| {
                                                    view! {
                                                        <option value=option.as_str() selected=option == current>
                                                            {option.as_str()}
                                                        </option>
                                                    }
                                                })
                                                .collect_view()}
                                        </select>
                                    </td>
                                    <td>
                                        {if user.active {
                                            view! { <Badge tone=Tone::Success>"Active"</Badge> }.into_any()
                                        } else {
                                            view! { <Badge tone=Tone::Neutral>"Disabled"</Badge> }.into_any()
                                        }}
                                    </td>
                                </tr>
                            }
                        }
                    </For>
                </DataTable>
            }
                .into_any()
        }}
    }
}
