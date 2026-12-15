use leptos::prelude::*;

/// A titled surface. The title is optional.
#[component]
pub fn Card(#[prop(optional, into)] title: Option<String>, children: Children) -> impl IntoView {
    view! {
        <section class="card">
            {title.map(|text| view! { <h2 class="card-title">{text}</h2> })}
            {children()}
        </section>
    }
}
