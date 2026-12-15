//! # session
//!
//! Everything a micro-frontend needs to behave like part of one product:
//!
//! * [`api`]     fetch helpers that send the CSRF header and handle `401`
//! * [`nav`]     navigation helpers and safe `?next=` handling
//! * [`events`]  typed cross-app messages over `BroadcastChannel`
//! * [`session`] the signed-in user, loaded from `GET /api/me`
//! * [`layout`]  `<ConsoleLayout>`: auth gate + header + toasts for any page
//!
//! The browser never holds the token: it lives in an `HttpOnly` cookie owned
//! by the gateway. Apps only ever ask "who am I?".

pub mod api;
pub mod events;
pub mod layout;
pub mod nav;
mod session_state;

pub use console_types::{AppManifest, Role, User};
pub use layout::{Apps, ConsoleLayout, use_apps};
pub use session_state::{Session, SessionState, provide_session, use_session};
