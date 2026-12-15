use leptos::{ev, prelude::*};

/// A modal dialog. Closes on backdrop click, the ✕ button and `Escape`.
#[component]
pub fn Modal(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] title: String,
    on_close: Callback<()>,
    children: ChildrenFn,
) -> impl IntoView {
    let title = StoredValue::new(title);

    // Lives as long as the page, which is as long as the modal does.
    window_event_listener(ev::keydown, move |event| {
        if open.get_untracked() && event.key() == "Escape" {
            on_close.run(());
        }
    });

    view! {
        <Show when=move || open.get()>
            <div class="modal-backdrop" on:click=move |_| on_close.run(())>
                <div
                    class="modal"
                    role="dialog"
                    aria-modal="true"
                    on:click=|event| event.stop_propagation()
                >
                    <div class="modal-head">
                        <h2>{title.get_value()}</h2>
                        <button class="icon-btn" aria-label="Close" on:click=move |_| on_close.run(())>
                            "✕"
                        </button>
                    </div>
                    <div class="modal-body">{children()}</div>
                </div>
            </div>
        </Show>
    }
}
