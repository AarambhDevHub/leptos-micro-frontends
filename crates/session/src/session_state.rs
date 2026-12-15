use console_types::{Role, User};
use leptos::{prelude::*, task::spawn_local};

use crate::api::{self, ApiError};

#[derive(Debug, Clone, PartialEq)]
pub enum SessionState {
    /// `/api/me` has not answered yet.
    Loading,
    Authenticated(User),
    Anonymous,
    /// The gateway could not be reached.
    Failed(String),
}

/// Handle to the current session. `Copy`, so it can move into any closure.
#[derive(Clone, Copy)]
pub struct Session {
    pub state: RwSignal<SessionState>,
}

impl Session {
    pub fn user(&self) -> Option<User> {
        match self.state.get() {
            SessionState::Authenticated(user) => Some(user),
            _ => None,
        }
    }

    pub fn role(&self) -> Option<Role> {
        self.user().map(|user| user.role)
    }

    /// `true` when signed in with at least `min`.
    ///
    /// **UI only.** Hiding a button is a courtesy; the gateway and backend
    /// enforce the real rule.
    pub fn has_role(&self, min: Role) -> bool {
        self.role().map(|role| role >= min).unwrap_or(false)
    }
}

/// Starts loading the user from `/api/me` and shares the result with every
/// descendant. [`crate::ConsoleLayout`] calls this for you.
pub fn provide_session() -> Session {
    let state = RwSignal::new(SessionState::Loading);

    spawn_local(async move {
        state.set(match api::get_json_quiet::<User>("/api/me").await {
            Ok(user) => SessionState::Authenticated(user),
            Err(ApiError::Unauthorized) => SessionState::Anonymous,
            Err(other) => SessionState::Failed(other.to_string()),
        });
    });

    let session = Session { state };
    provide_context(session);
    session
}

pub fn use_session() -> Session {
    expect_context::<Session>()
}
