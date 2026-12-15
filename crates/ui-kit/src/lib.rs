//! # ui-kit
//!
//! The "common directory of components" shared by every micro-frontend.
//! It has no knowledge of auth or the network: it only draws things.
//!
//! Every app also links `assets/theme.css` from its `index.html`, so the look
//! stays identical no matter which app is on screen.

mod badge;
mod button;
mod card;
mod field;
mod format;
mod header;
mod modal;
mod spinner;
mod table;
pub mod theme;
mod toast;

pub use badge::{Badge, Tone};
pub use button::{Button, ButtonVariant};
pub use card::Card;
pub use field::TextField;
pub use format::{initials, money, thousands};
pub use header::{AppHeader, NavItem};
pub use modal::Modal;
pub use spinner::Spinner;
pub use table::DataTable;
pub use toast::{ToastHost, ToastKind, Toasts, provide_toasts, use_toasts};

/// Everything most apps need, in one import.
pub mod prelude {
    pub use crate::{
        AppHeader, Badge, Button, ButtonVariant, Card, DataTable, Modal, NavItem, Spinner, TextField,
        ToastHost, ToastKind, Toasts, Tone, initials, money, provide_toasts, thousands, use_toasts,
    };
}
