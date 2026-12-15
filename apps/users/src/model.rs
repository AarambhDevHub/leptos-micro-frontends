use console_types::Role;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserRow {
    pub id: u32,
    pub name: String,
    pub email: String,
    pub role: Role,
    pub active: bool,
}

/// Changes one user's role. Returns `false` if the user does not exist or the
/// change would remove the last administrator.
pub fn set_role(users: &mut [UserRow], id: u32, role: Role) -> bool {
    let admins = users.iter().filter(|u| u.role == Role::Admin && u.active).count();
    let Some(user) = users.iter_mut().find(|u| u.id == id) else { return false };
    if user.role == Role::Admin && role != Role::Admin && admins <= 1 {
        return false;
    }
    user.role = role;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: u32, role: Role, active: bool) -> UserRow {
        UserRow { id, name: format!("U{id}"), email: format!("u{id}@x.dev"), role, active }
    }

    #[test]
    fn changes_roles() {
        let mut users = vec![user(1, Role::Admin, true), user(2, Role::Viewer, true)];
        assert!(set_role(&mut users, 2, Role::Manager));
        assert_eq!(users[1].role, Role::Manager);
        assert!(!set_role(&mut users, 99, Role::Admin));
    }

    #[test]
    fn never_removes_the_last_admin() {
        let mut users = vec![user(1, Role::Admin, true), user(2, Role::Viewer, true)];
        assert!(!set_role(&mut users, 1, Role::Viewer));
        assert_eq!(users[0].role, Role::Admin);

        users.push(user(3, Role::Admin, true));
        assert!(set_role(&mut users, 1, Role::Viewer));
    }

    #[test]
    fn inactive_admins_do_not_count() {
        let mut users = vec![user(1, Role::Admin, true), user(2, Role::Admin, false)];
        assert!(!set_role(&mut users, 1, Role::Manager));
    }
}
