//! Cross-app, cross-tab messages.
//!
//! Micro-frontends are separate documents, so they cannot share Rust state.
//! `BroadcastChannel` delivers a message to every other tab/frame on the same
//! origin: ideal for "the user logged out" or "an order was created".

use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{BroadcastChannel, MessageEvent};

const CHANNEL: &str = "aarambh-console";

/// Every message the apps can exchange. Add a variant to add a message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ConsoleEvent {
    /// The user logged out somewhere: every tab should leave.
    Logout,
    /// An API call returned 401.
    SessionExpired,
    ThemeChanged {
        theme: String,
    },
    /// Emitted by Orders, consumed by Analytics.
    OrderCreated {
        id: u32,
        customer: String,
        amount_cents: u64,
    },
}

pub fn encode(event: &ConsoleEvent) -> Result<String, serde_json::Error> {
    serde_json::to_string(event)
}

pub fn decode(raw: &str) -> Result<ConsoleEvent, serde_json::Error> {
    serde_json::from_str(raw)
}

/// Sends an event to every *other* tab or frame. Fails silently: events are
/// best-effort notifications, never the source of truth.
pub fn emit(event: &ConsoleEvent) {
    let Ok(payload) = encode(event) else { return };
    if let Ok(channel) = BroadcastChannel::new(CHANNEL) {
        let _ = channel.post_message(&JsValue::from_str(&payload));
        channel.close();
    }
}

/// Subscribes for the rest of the page's life. Malformed messages are ignored.
pub fn listen(handler: impl Fn(ConsoleEvent) + 'static) {
    let Ok(channel) = BroadcastChannel::new(CHANNEL) else { return };
    let callback = Closure::<dyn FnMut(MessageEvent)>::new(move |message: MessageEvent| {
        if let Some(raw) = message.data().as_string()
            && let Ok(event) = decode(&raw)
        {
            handler(event);
        }
    });
    channel.set_onmessage(Some(callback.as_ref().unchecked_ref()));
    // One listener per page, for the page's whole life: intentionally leaked.
    callback.forget();
    std::mem::forget(channel);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_round_trip_through_json() {
        let event = ConsoleEvent::OrderCreated { id: 7, customer: "Asha".into(), amount_cents: 1999 };
        let raw = encode(&event).unwrap();
        assert!(raw.contains(r#""type":"OrderCreated""#));
        assert_eq!(decode(&raw).unwrap(), event);
        assert_eq!(decode(&encode(&ConsoleEvent::Logout).unwrap()).unwrap(), ConsoleEvent::Logout);
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(decode("not json").is_err());
        assert!(decode(r#"{"type":"Nope"}"#).is_err());
    }
}
