use leptos::prelude::*;

/// A themed table. Pass the column titles and put `<tr>` rows in the children.
///
/// ```ignore
/// <DataTable headers=vec!["Customer", "Total"]>
///     <tr><td>"Asha"</td><td>"$10.00"</td></tr>
/// </DataTable>
/// ```
#[component]
pub fn DataTable(headers: Vec<&'static str>, children: Children) -> impl IntoView {
    view! {
        <div class="table-wrap">
            <table class="table">
                <thead>
                    <tr>
                        {headers.into_iter().map(|title| view! { <th scope="col">{title}</th> }).collect_view()}
                    </tr>
                </thead>
                <tbody>{children()}</tbody>
            </table>
        </div>
    }
}
