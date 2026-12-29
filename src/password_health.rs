//! Weak and repeated login passwords, found on this computer.
use anyhow::Result;
use zeroize::Zeroizing;

/// Highest strength score that still counts as weak.
const WEAK_SCORE: u8 = 2;

pub struct Login {
    pub id: String,
    pub username: String,
    pub password: Zeroizing<String>,
}

/// The logins that share one password.
pub struct Group {
    pub password: Zeroizing<String>,
    pub ids: Vec<String>,
    pub weak: bool,
    /// How often the password appears in known breaches; `None` until it was looked up.
    pub breaches: Option<u64>,
}
impl Group {
    pub fn reused(&self) -> bool {
        self.ids.len() > 1
    }

    pub fn exposed(&self) -> bool {
        self.breaches.is_some_and(|count| count > 0)
    }
}

/// Groups logins by password and rates each password.
///
/// # Errors
/// Fails when a password cannot be rated.
pub fn assess(logins: Vec<Login>) -> Result<Vec<Group>> {
    let mut groups: Vec<Group> = Vec::new();
    for login in logins {
        // An overlong username only loses its place in the rating.
        let context = if login.username.len() <= 1024 {
            &login.username
        } else {
            ""
        };
        let weak = crate::registration::password_strength(&login.password, context)?
            .is_some_and(|score| score <= WEAK_SCORE);
        if let Some(group) = groups
            .iter_mut()
            .find(|group| group.password == login.password)
        {
            group.ids.push(login.id);
            group.weak |= weak;
        } else {
            groups.push(Group {
                password: login.password,
                ids: vec![login.id],
                weak,
                breaches: None,
            });
        }
    }
    Ok(groups)
}
