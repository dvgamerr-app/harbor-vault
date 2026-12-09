//! Source form constraints applied before encrypting or sending a mutation.
use crate::{search::whitespace, send, send_policy};
use anyhow::{Result, ensure};
use chrono::{DateTime, Utc};

pub(crate) fn emails(values: &[String], policy: &send_policy::Options) -> Result<()> {
    ensure!(!values.is_empty(), "Enter at least one recipient email");
    ensure!(
        values.join(",").encode_utf16().count() < 2500,
        "Recipient emails must be shorter than 2500 characters"
    );
    for value in values {
        let value = value.trim_matches(whitespace);
        let (local, domain) = value
            .split_once('@')
            .ok_or_else(|| anyhow::anyhow!("Invalid recipient email"))?;
        ensure!(
            !local.is_empty()
                && !domain.is_empty()
                && !value.chars().any(|ch| whitespace(ch) || ch == ',')
                && !domain.contains('@')
                && domain
                    .char_indices()
                    .any(|(index, ch)| ch == '.' && index > 0 && index + 1 < domain.len()),
            "Invalid recipient email"
        );
        if let Some(allowed) = &policy.allowed_domains {
            ensure!(
                allowed.is_empty() || allowed.contains(&domain.to_lowercase()),
                "Recipient email domain is not allowed by policy"
            );
        }
    }
    Ok(())
}

pub(crate) fn authentication(
    auth: &send::Authentication,
    policy: &send_policy::Options,
) -> Result<send::Access> {
    Ok(match auth {
        send::Authentication::None => send::Access::None,
        send::Authentication::Password(password) => {
            ensure!(!password.chars().all(whitespace), "Enter a Send password");
            send::Access::Password
        }
        send::Authentication::Emails(values) => {
            emails(values, policy)?;
            send::Access::Email
        }
    })
}

pub(crate) fn draft(
    draft: &send::Draft,
    auth: send::Access,
    policy: &send_policy::Options,
    premium: bool,
    now: DateTime<Utc>,
    previous: Option<&send::View>,
) -> Result<()> {
    use send::{Access, Content};
    use send_policy::{Authentication, Kind};
    ensure!(!policy.disabled, "Send is disabled by organization policy");
    let kind = match draft.content {
        Content::Text { .. } => Kind::Text,
        Content::File(_) => Kind::File,
        Content::Item(_) => Kind::Item,
    };
    ensure!(
        policy.allowed_types.contains(&kind),
        "This Send type is disabled by organization policy"
    );
    ensure!(!draft.name.is_empty(), "Enter a Send name");
    if let Content::File(file) = &draft.content {
        ensure!(!file.name.is_empty(), "File Send is missing a file name");
        ensure!(
            previous.is_some() || premium,
            "Creating a File Send requires Premium"
        );
    }
    ensure!(
        draft
            .max_access_count
            .is_none_or(|count| count > 0 && count <= i32::MAX as u32),
        "Invalid Send access limit"
    );
    ensure!(
        !draft.hide_email || policy.hide_email_allowed,
        "Organization policy requires the sender email to be visible"
    );
    ensure!(
        matches!(
            (policy.authentication, auth),
            (Authentication::Any, _)
                | (Authentication::Password, Access::Password)
                | (Authentication::Email, Access::Email)
        ),
        "Send authentication does not satisfy organization policy"
    );
    ensure!(
        auth != Access::Email || premium,
        "Email verification requires Premium"
    );
    ensure!(
        kind != Kind::Item || auth == Access::Email,
        "Item Sends require email verification"
    );
    if let Some(hours) = policy.deletion_hours
        && previous.is_none_or(|view| view.draft.deletion_date != draft.deletion_date)
    {
        let deadline = now
            .checked_add_signed(chrono::Duration::hours(i64::from(hours)))
            .ok_or_else(|| anyhow::anyhow!("Send deletion policy overflows"))?;
        ensure!(
            draft.deletion_date <= deadline,
            "Send deletion date exceeds organization policy"
        );
    }
    Ok(())
}
